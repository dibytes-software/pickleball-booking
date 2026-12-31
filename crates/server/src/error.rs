//! What goes wrong, in a form for people and for programs.

use std::collections::BTreeMap;

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use rules::input::Checked;
use serde::Serialize;
use serde_json::Value;

/// The answer to a request that was refused or failed. Its shape is `ApiProblem` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct Problem {
    #[serde(skip)]
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<&'static str, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl Problem {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            fields: BTreeMap::new(),
            data: None,
        }
    }

    /// A step that is not possible as things stand, such as "taken" or "decided".
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    pub fn refused(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Not found")
    }

    /// Wrong fields, each with a sentence that says what to fix.
    pub fn fields(fields: BTreeMap<&'static str, String>) -> Self {
        Self {
            fields,
            ..Self::refused("check_fields", "Please check the marked fields.")
        }
    }

    pub fn with_data(self, data: impl Serialize) -> Self {
        Self {
            data: serde_json::to_value(data).ok(),
            ..self
        }
    }

    /// Something broke. People get a plain sentence, the log gets a word about the kind.
    pub fn broken(what: &str) -> Self {
        tracing::error!(what, "request failed");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "wrong",
            "Something went wrong on our side. Nothing was changed. Please try again.",
        )
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.status, axum::Json(self)).into_response()
    }
}

impl From<sqlx::Error> for Problem {
    /// Database messages can quote what people typed, so only the code and the name of the rule are logged.
    fn from(e: sqlx::Error) -> Self {
        match e.as_database_error() {
            Some(d) => {
                let code = d.code().unwrap_or_default();
                Self::broken(&format!(
                    "database {code} {}",
                    d.constraint().unwrap_or_default()
                ))
            }
            None => Self::broken(match e {
                sqlx::Error::RowNotFound => "database: no row",
                sqlx::Error::PoolTimedOut => "database: no free connection",
                sqlx::Error::Io(_) => "database: connection lost",
                _ => "database",
            }),
        }
    }
}

/// The body of a request, sent as JSON. Fields that nobody asked for are ignored; a body that cannot be read is
/// refused in the usual shape.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(Problem))]
pub struct Sent<T>(pub T);

/// A part of the address, such as the id of a payment. One that cannot be an id is "Not found".
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(Problem))]
pub struct At<T>(pub T);

/// What stands after the ? of the address.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(Problem))]
pub struct Asked<T>(pub T);

/// The details of a rejection can quote what people typed, so nobody gets to read them.
fn unreadable() -> Problem {
    let message = "This request could not be read. Please load the page again.";
    Problem::refused("check_fields", message)
}

impl From<JsonRejection> for Problem {
    fn from(e: JsonRejection) -> Self {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            return Self::new(e.status(), "too_big", "This is too big to send.");
        }
        unreadable()
    }
}

impl From<PathRejection> for Problem {
    fn from(_: PathRejection) -> Self {
        Self::not_found()
    }
}

impl From<QueryRejection> for Problem {
    fn from(_: QueryRejection) -> Self {
        unreadable()
    }
}

/// The cleaned value of one field. If it is wrong, the sentence that says what to fix goes to `wrong`.
pub fn check<T>(
    wrong: &mut BTreeMap<&'static str, String>,
    field: &'static str,
    checked: Result<T, impl ToString>,
) -> Option<T> {
    checked
        .map_err(|fix| wrong.insert(field, fix.to_string()))
        .ok()
}

/// The cleaned value of a field that may stay empty.
pub fn optional<T>(
    wrong: &mut BTreeMap<&'static str, String>,
    field: &'static str,
    typed: Option<&str>,
    clean: fn(&str) -> Checked<T>,
) -> Option<T> {
    let typed = typed.filter(|text| !text.trim().is_empty())?;
    check(wrong, field, clean(typed))
}

/// Did the database refuse because of this rule (name of a primary or unique index, or of a check)?
pub fn broke_rule(e: &sqlx::Error, rule: &str) -> bool {
    e.as_database_error()
        .is_some_and(|d| d.constraint() == Some(rule))
}
