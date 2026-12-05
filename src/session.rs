// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Sign-in sessions: the cookie, expiry, the checks against forged requests, the forced password
//! change and the right of the caller.

use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, Uri, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{TryRng, rngs::SysRng};

use crate::{
    auth,
    error::ApiError,
    model::Role,
    rights::{self, Right},
    store::{AccountStore, DatabaseView, SessionRecord, Store},
};

/// Name of the session cookie.
pub const COOKIE: &str = "cb_session";
/// Prefix of every session token, so that secret scanners can find leaked ones.
pub const SESSION_PREFIX: &str = "cbs_";
/// Header that carries the CSRF token on writes.
pub const CSRF_HEADER: &str = "x-csrf-token";
/// A session unused for this long ends.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// A session never lives longer than this.
pub const LIFETIME: Duration = Duration::from_secs(12 * 60 * 60);
/// The last use is written at most this often.
const TOUCH_EVERY: Duration = Duration::from_secs(60);

/// A freshly generated session token. It has no `Debug`, so it cannot be logged by accident.
pub struct NewToken {
    /// Value of the cookie.
    pub clear: String,
    /// What the broker keeps.
    pub hash: [u8; 32],
}

/// Generates 256 random bits from the operating system.
pub fn generate() -> Result<NewToken, rand::rngs::SysError> {
    let mut bytes = [0_u8; 32];
    SysRng.try_fill_bytes(&mut bytes)?;
    let clear = format!("{SESSION_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
    let hash = auth::hash(&clear);
    Ok(NewToken { clear, hash })
}

/// The CSRF token of a session. It is derived from the session token with a hash, so the broker
/// can give it again to the holder of the cookie without storing it, and it reveals nothing
/// about the cookie.
pub fn csrf_token(session_token: &str) -> String {
    URL_SAFE_NO_PAD.encode(auth::hash(&format!("contract-broker csrf:{session_token}")))
}

/// The session token of the `Cookie` headers.
pub fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == COOKIE && value.starts_with(SESSION_PREFIX))
        .map(|(_, value)| value)
}

/// The cookie. `Secure` is always set: there is no setting that removes it.
fn cookie(value: &str, extra: &str) -> String {
    format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Secure{extra}")
}

/// The `Set-Cookie` value that signs the browser in.
pub fn set_cookie(token: &str) -> Result<HeaderValue, ApiError> {
    let mut value = HeaderValue::try_from(cookie(token, ""))
        .map_err(|error| ApiError::Internal(Box::new(error)))?;
    value.set_sensitive(true);
    Ok(value)
}

/// The `Set-Cookie` value that removes the cookie.
pub fn clear_cookie() -> Result<HeaderValue, ApiError> {
    HeaderValue::try_from(cookie("", "; Max-Age=0"))
        .map_err(|error| ApiError::Internal(Box::new(error)))
}

/// A checked session of an enabled account.
#[derive(Debug, Clone)]
pub struct Session {
    /// What the store knows.
    pub record: SessionRecord,
    /// The CSRF token that writes must send.
    pub csrf_token: String,
}

impl Session {
    /// Refuses a write that a page of another site could have caused: the request must be JSON,
    /// come from the same host and carry the CSRF token of this session.
    pub fn check_csrf(&self, headers: &HeaderMap, uri: &Uri) -> Result<(), ApiError> {
        check_same_site(headers, uri)?;
        let sent = headers
            .get(CSRF_HEADER)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::Csrf)?;
        // Digests are compared: the time taken tells nothing usable about the token.
        if auth::hash(sent).as_slice() == self.record.csrf_hash.as_slice() {
            Ok(())
        } else {
            Err(ApiError::Csrf)
        }
    }

    /// Refuses an account that has to change its password first, then a role without the right.
    pub fn require(&self, right: Right) -> Result<(), ApiError> {
        if self.record.must_change_password {
            return Err(ApiError::PasswordChangeRequired);
        }
        if rights::allows(self.role(), right) {
            Ok(())
        } else {
            Err(ApiError::RoleForbidden)
        }
    }

    /// Role of the account now.
    pub fn role(&self) -> Role {
        self.record.role
    }

    /// Username of the account.
    pub fn username(&self) -> &str {
        &self.record.username
    }
}

/// The checks that need no session: a JSON body (a form of another site cannot send one without
/// the browser asking first) and, when the browser names the origin, the same host.
pub fn check_same_site(headers: &HeaderMap, uri: &Uri) -> Result<(), ApiError> {
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(ApiError::Csrf);
    }
    if same_origin(headers, uri) {
        Ok(())
    } else {
        Err(ApiError::Csrf)
    }
}

/// Whether the origin the browser names, when it names one, is the host of the request.
pub fn same_origin(headers: &HeaderMap, uri: &Uri) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .or_else(|| uri.authority().map(axum::http::uri::Authority::as_str));
    let from = origin.to_str().ok().and_then(|origin| {
        origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
    });
    matches!((from, host), (Some(from), Some(host)) if from.eq_ignore_ascii_case(host))
}

/// Whether the record still lets its holder in.
fn is_live(record: &SessionRecord) -> bool {
    let idle = record.now.signed_duration_since(record.last_seen_at);
    !record.disabled
        && record.now < record.expires_at
        && idle.to_std().map_or(true, |idle| idle < IDLE_TIMEOUT)
}

/// The session of the request: 401 without a cookie, for an unknown or expired session and for a
/// disabled account. Role and state are read on every request, so changes take effect at once.
pub async fn authenticate<S: AccountStore>(
    store: &S,
    headers: &HeaderMap,
) -> Result<Session, ApiError> {
    let token = cookie_token(headers).ok_or(ApiError::Unauthenticated)?;
    let record = store
        .session(&auth::hash(token))
        .await?
        .filter(is_live)
        .ok_or(ApiError::Unauthenticated)?;
    let unrecorded = record.now.signed_duration_since(record.last_seen_at);
    if unrecorded.to_std().is_ok_and(|time| time >= TOUCH_EVERY) {
        store.touch_session(record.id).await?;
    }
    Ok(Session {
        csrf_token: csrf_token(token),
        record,
    })
}

/// What the caller of this request is shown of the database: the details only with a live
/// session. A session that cannot be checked counts as none.
pub async fn database_view<S: Store + AccountStore>(
    store: &S,
    headers: &HeaderMap,
) -> DatabaseView {
    let signed_in = authenticate(store, headers).await.is_ok();
    DatabaseView::of(store.database_status(), signed_in)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderName;
    use chrono::{TimeDelta, Utc};

    use super::*;

    fn record() -> SessionRecord {
        let now = Utc::now();
        SessionRecord {
            id: 1,
            user_id: 2,
            username: "ada".into(),
            role: Role::Writer,
            disabled: false,
            must_change_password: false,
            csrf_hash: auth::hash("token").to_vec(),
            last_seen_at: now,
            expires_at: now + TimeDelta::hours(1),
            now,
        }
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.append(
                HeaderName::from_static(name),
                HeaderValue::from_str(value).unwrap(),
            );
        }
        headers
    }

    #[test]
    fn tokens_are_random_and_the_cookie_is_always_secure() {
        // covers: REQ-045
        let first = generate().unwrap();
        let second = generate().unwrap();
        assert!(first.clear.starts_with(SESSION_PREFIX));
        assert_eq!(first.clear.len(), SESSION_PREFIX.len() + 43);
        assert_ne!(first.clear, second.clear);
        assert_eq!(first.hash, auth::hash(&first.clear));
        assert_ne!(csrf_token(&first.clear), csrf_token(&second.clear));
        assert!(!csrf_token(&first.clear).contains(&first.clear[4..]));
        for cookie in [set_cookie(&first.clear).unwrap(), clear_cookie().unwrap()] {
            let text = cookie.to_str().unwrap();
            for attribute in ["Secure", "HttpOnly", "SameSite=Strict", "Path=/"] {
                assert!(text.contains(attribute), "{attribute}: {text}");
            }
        }
        assert!(set_cookie("bad\nvalue").is_err());
    }

    #[test]
    fn the_cookie_is_found_among_others() {
        let found = |value: &str| cookie_token(&headers(&[("cookie", value)])).map(str::to_owned);
        assert_eq!(found("a=1; cb_session=cbs_x; b=2"), Some("cbs_x".into()));
        assert_eq!(found("cb_session=other"), None);
        assert_eq!(found("xcb_session=cbs_x"), None);
        assert_eq!(found("cb_session"), None);
        assert_eq!(cookie_token(&HeaderMap::new()), None);
        let two = headers(&[("cookie", "a=1"), ("cookie", "cb_session=cbs_y")]);
        assert_eq!(cookie_token(&two), Some("cbs_y"));
    }

    #[test]
    fn sessions_expire_when_idle_old_or_disabled() {
        // covers: REQ-035
        assert!(is_live(&record()));
        let change = |edit: fn(&mut SessionRecord)| {
            let mut record = record();
            edit(&mut record);
            is_live(&record)
        };
        assert!(change(|r| r.last_seen_at = r.now - TimeDelta::minutes(29)));
        assert!(!change(|r| r.last_seen_at = r.now - TimeDelta::minutes(30)));
        assert!(!change(|r| r.expires_at = r.now));
        assert!(!change(|r| r.disabled = true));
        // A clock that moved back does not end the session.
        assert!(change(|r| r.last_seen_at = r.now + TimeDelta::seconds(1)));
    }

    #[test]
    fn writes_need_json_the_token_and_the_same_origin() {
        // covers: REQ-040
        let session = Session {
            record: record(),
            csrf_token: "token".into(),
        };
        let uri = Uri::from_static("/api/v1/session");
        let check = |pairs: &[(&'static str, &str)]| session.check_csrf(&headers(pairs), &uri);
        let json = ("content-type", "Application/JSON; charset=utf-8");
        let token = (CSRF_HEADER, "token");
        let host = ("host", "broker.example:8443");
        assert!(check(&[json, token]).is_ok());
        let own = ("origin", "https://Broker.example:8443");
        assert!(check(&[json, token, host, own]).is_ok());
        for refused in [
            &[token][..],
            &[("content-type", "text/plain"), token],
            &[json],
            &[json, (CSRF_HEADER, "other")],
            &[json, token, host, ("origin", "https://evil.example")],
            &[json, token, host, ("origin", "null")],
            &[json, token, ("origin", "https://broker.example:8443")],
        ] {
            assert!(matches!(check(refused), Err(ApiError::Csrf)), "{refused:?}");
        }
        // HTTP/2 names the host in the request target.
        let absolute = Uri::from_static("https://broker.example/api/v1/session");
        let sent = headers(&[json, token, ("origin", "https://broker.example")]);
        assert!(session.check_csrf(&sent, &absolute).is_ok());
    }

    #[test]
    fn the_password_change_comes_before_the_rights() {
        // covers: REQ-038, REQ-040
        let mut session = Session {
            record: record(),
            csrf_token: String::new(),
        };
        assert!(session.require(Right::ManageTeams).is_ok());
        assert!(matches!(
            session.require(Right::ManageUsers),
            Err(ApiError::RoleForbidden)
        ));
        session.record.role = Role::Admin;
        session.record.must_change_password = true;
        for right in [Right::ViewData, Right::ManageUsers] {
            assert!(matches!(
                session.require(right),
                Err(ApiError::PasswordChangeRequired)
            ));
        }
        assert_eq!(session.username(), "ada");
    }
}
