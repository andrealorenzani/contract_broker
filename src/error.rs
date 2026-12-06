// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Errors of the HTTP interface.

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::{
    account::{HashError, PolicyError},
    definitions::DocumentError,
    model::{NameError, RoleError, UsernameError},
    settings::SettingsError,
    store::StoreError,
};

/// An error answered to an HTTP client as `{"error": code, "message": text}`.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Missing, unknown or revoked token.
    #[error("a valid bearer token is required")]
    Unauthorized,
    /// Valid token whose team does not own the service.
    #[error("the team of the token does not own this service")]
    Forbidden,
    /// No sign-in session, or one that ended, or a disabled account.
    #[error("sign in first")]
    Unauthenticated,
    /// Sign-in refused: the same for an unknown user, a wrong password and a disabled account.
    #[error("wrong username or password")]
    InvalidCredentials,
    /// A session write that does not prove it comes from the broker's own page or tools.
    #[error("the request needs a JSON content type, a valid X-CSRF-Token and the same origin")]
    Csrf,
    /// The account must change its password before anything else.
    #[error("change the password first")]
    PasswordChangeRequired,
    /// The role of the account does not allow the action.
    #[error("your role does not allow this")]
    RoleForbidden,
    /// No database is connected: nothing is read or written.
    #[error("no database is connected: nothing can be read or written")]
    NoDatabase,
    /// The set-up routes need the token of the address the launcher opened.
    #[error("set-up needs the address printed by the broker when it started")]
    SetupToken,
    /// The database given at set-up does not answer; the reason never holds the password.
    #[error("{0}")]
    DatabaseUnreachable(String),
    /// Too many attempts from this address.
    #[error("too many requests")]
    TooManyRequests,
    /// A page, sign-in or account call over plain HTTP from another machine.
    #[error("this is served over HTTPS, or over plain HTTP from the broker's own machine only")]
    HttpsRequired,
    /// A request for another host name or from another origin.
    #[error("this broker is not served under that host name or origin")]
    ForbiddenHost,
    /// The change collides with what exists.
    #[error("{0}")]
    Conflict(String),
    /// The service, version, environment or document does not exist.
    #[error("{0}")]
    NotFound(String),
    /// The request body is over the limit.
    #[error("the request body is too large")]
    TooLarge,
    /// The request body could not be received.
    #[error("the request body could not be read")]
    BadBody,
    /// Invalid name or document.
    #[error("{0}")]
    Invalid(String),
    /// A failure of the broker; the detail is only logged.
    #[error("internal error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl ApiError {
    /// HTTP status and error code.
    pub fn status(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            Self::Csrf => (StatusCode::FORBIDDEN, "csrf_failed"),
            Self::PasswordChangeRequired => (StatusCode::FORBIDDEN, "password_change_required"),
            Self::RoleForbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            Self::NoDatabase => (StatusCode::SERVICE_UNAVAILABLE, "no_database"),
            Self::SetupToken => (StatusCode::FORBIDDEN, "setup_token_invalid"),
            Self::DatabaseUnreachable(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "database_unreachable")
            }
            Self::HttpsRequired => (StatusCode::FORBIDDEN, "https_required"),
            Self::ForbiddenHost => (StatusCode::FORBIDDEN, "forbidden_host"),
            Self::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, "too_many_requests"),
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            Self::BadBody => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        match error {
            // The token was revoked, or its team removed, while the request ran.
            StoreError::Unknown("token") => Self::Unauthorized,
            StoreError::Unknown("service") => Self::NotFound("unknown service".into()),
            StoreError::NotOwner => Self::Forbidden,
            StoreError::Unknown(what) => Self::Invalid(format!("unknown {what}")),
            conflict @ (StoreError::Exists(_)
            | StoreError::LastAdmin
            | StoreError::NameTaken(_)) => Self::Conflict(conflict.to_string()),
            StoreError::NoDatabase => Self::NoDatabase,
            other => Self::Internal(Box::new(other)),
        }
    }
}

impl From<HashError> for ApiError {
    fn from(error: HashError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<rand::rngs::SysError> for ApiError {
    fn from(error: rand::rngs::SysError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<UsernameError> for ApiError {
    fn from(error: UsernameError) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<RoleError> for ApiError {
    fn from(error: RoleError) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<PolicyError> for ApiError {
    fn from(error: PolicyError) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<NameError> for ApiError {
    fn from(error: NameError) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<DocumentError> for ApiError {
    fn from(error: DocumentError) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<SettingsError> for ApiError {
    fn from(error: SettingsError) -> Self {
        match error {
            shadowed @ SettingsError::Shadowed { .. } => Self::Conflict(shadowed.to_string()),
            internal @ (SettingsError::Io { .. } | SettingsError::NoPath) => {
                Self::Internal(Box::new(internal))
            }
            other => Self::Invalid(other.to_string()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = self.status();
        if let Self::Internal(cause) = &self {
            tracing::error!(error = %cause, "request failed");
        }
        let body = Json(json!({ "error": code, "message": self.to_string() }));
        let mut response = (status, body).into_response();
        // Only the token routes ask for a bearer token.
        if matches!(self, Self::Unauthorized) {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                header::HeaderValue::from_static("Bearer"),
            );
        }
        response
    }
}
