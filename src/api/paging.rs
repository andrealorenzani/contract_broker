// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Paging of the lists (REQ-191, REQ-192): `page` (from 1) and `size` (at most 500) in the query,
//! the same JSON body as an unpaged answer and the total in the header `X-Total-Count`.

use axum::{
    Json,
    http::HeaderName,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::Value;

use crate::error::ApiError;

/// Largest page; a larger size is cut to it.
pub const SIZE_MAX: u32 = 500;
/// Size of a page when only its number is given, and of the lists of the configuration page.
pub const SIZE_DEFAULT: u32 = 100;
const TOTAL: HeaderName = HeaderName::from_static("x-total-count");

/// The two parameters as written; they are checked by [`PageQuery::page`].
#[derive(Debug, Default, Deserialize)]
pub(super) struct PageQuery {
    page: Option<String>,
    size: Option<String>,
}

/// One page of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Page {
    number: u32,
    pub size: u32,
}

fn number(name: &str, text: &str) -> Result<u32, ApiError> {
    match text.parse::<u64>() {
        // A huge number is a page past the end, or a size to be cut.
        Ok(value) if value > 0 => Ok(u32::try_from(value).unwrap_or(u32::MAX)),
        _ => Err(ApiError::Invalid(format!(
            "the query parameter '{name}' must be a whole number from 1"
        ))),
    }
}

impl PageQuery {
    /// The page asked for; none when neither parameter is given.
    pub(super) fn page(&self) -> Result<Option<Page>, ApiError> {
        if self.page.is_none() && self.size.is_none() {
            return Ok(None);
        }
        let page = self.page.as_deref().map(|text| number("page", text));
        let size = self.size.as_deref().map(|text| number("size", text));
        Ok(Some(Page {
            number: page.transpose()?.unwrap_or(1),
            size: size.transpose()?.unwrap_or(SIZE_DEFAULT).min(SIZE_MAX),
        }))
    }

    /// The page of a list whose size is fixed: only `page` counts.
    pub(super) fn fixed(&self) -> Result<Option<Page>, ApiError> {
        let only = Self {
            page: self.page.clone(),
            size: None,
        };
        only.page()
    }
}

impl Page {
    /// How many rows come before this page.
    pub(super) fn offset(self) -> i64 {
        i64::from(self.number - 1).saturating_mul(i64::from(self.size))
    }

    /// The rows of this page out of the whole list.
    fn of<T>(self, rows: Vec<T>) -> Vec<T> {
        rows.into_iter()
            .skip(usize::try_from(self.offset()).unwrap_or(usize::MAX))
            .take(usize::try_from(self.size).unwrap_or(usize::MAX))
            .collect()
    }
}

/// A paged answer: the body and the number of rows of the whole list.
pub(super) fn counted(body: Value, total: i64) -> Response {
    ([(TOTAL, total.to_string())], Json(body)).into_response()
}

/// The answer `{name: rows}` for a list read whole: all of it, or the page asked for.
pub(super) fn answer<T: serde::Serialize>(
    page: Option<Page>,
    name: &'static str,
    rows: Vec<T>,
) -> Response {
    let Some(page) = page else {
        return Json(serde_json::json!({ name: rows })).into_response();
    };
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    counted(serde_json::json!({ name: page.of(rows) }), total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(page: Option<&str>, size: Option<&str>) -> Result<Option<(u32, u32)>, ApiError> {
        let query = PageQuery {
            page: page.map(str::to_owned),
            size: size.map(str::to_owned),
        };
        Ok(query.page()?.map(|page| (page.number, page.size)))
    }

    // covers: REQ-191, REQ-192
    #[test]
    fn pages_are_numbered_from_one_and_hold_at_most_500_rows() {
        assert_eq!(asked(None, None).unwrap(), None);
        assert_eq!(asked(Some("3"), None).unwrap(), Some((3, 100)));
        assert_eq!(asked(None, Some("7")).unwrap(), Some((1, 7)));
        assert_eq!(asked(Some("2"), Some("501")).unwrap(), Some((2, 500)));
        assert_eq!(
            asked(Some("99999999999"), None).unwrap(),
            Some((u32::MAX, 100))
        );
        for wrong in ["0", "-1", "1.5", "two", ""] {
            assert!(asked(Some(wrong), None).is_err(), "{wrong}");
            assert!(asked(None, Some(wrong)).is_err(), "{wrong}");
        }
        let rows: Vec<u32> = (0..250).collect();
        let page = |number| Page { number, size: 100 };
        assert_eq!(page(3).of(rows.clone()).len(), 50);
        assert!(page(4).of(rows.clone()).is_empty());
        assert!(page(u32::MAX).of(rows).is_empty());
        let fixed = PageQuery {
            page: Some("2".into()),
            size: Some("7".into()),
        };
        assert_eq!(fixed.fixed().unwrap(), Some(page(2)));
        assert_eq!(PageQuery::default().fixed().unwrap(), None);
    }
}
