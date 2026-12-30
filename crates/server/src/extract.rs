//! What a request carries. axum's own `Json`, `Path` and `Query`, except that a wrong one is refused in the shape of
//! `ApiProblem`. Answers still use `axum::Json`.

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts};
use axum::http::StatusCode;

use crate::Problem;

#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(Problem))]
pub struct Json<T>(pub T);

/// A part of the address that cannot be read, such as a day "x", names nothing: "Not found".
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(Problem))]
pub struct Path<T>(pub T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(Problem))]
pub struct Query<T>(pub T);

/// The details of a rejection can quote what people typed, so nobody gets to read them.
fn unreadable() -> Problem {
    Problem::refused(
        "check_fields",
        "Something in this request cannot be read. Please load the page again.",
    )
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
