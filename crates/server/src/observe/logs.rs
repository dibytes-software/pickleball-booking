//! Log lines as JSON, each with time, level and the number of the request it belongs to. A line never holds a name, an
//! email, a mobile or reference number, a link or a key (NFR-27): only patterns of addresses, own numbers, counts.

use std::sync::Arc;
use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderValue, Method};
use axum::middleware::Next;
use axum::response::Response;
use tracing::Instrument;
use uuid::Uuid;

/// First thing in the program. A panic is logged with its place only, because its message can quote what people typed.
pub fn start() {
    super::counters::handle();
    tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_current_span(true)
        .with_span_list(false)
        .init();
    std::panic::set_hook(Box::new(|panic| {
        let at = panic
            .location()
            .map(ToString::to_string)
            .unwrap_or_default();
        tracing::error!(at, "stopped by a mistake in the program");
    }));
}

/// Around every request: gives it a number, which also goes back to the browser, and counts it.
pub async fn request(
    State(venue): State<Arc<str>>,
    route: Option<MatchedPath>,
    request: Request,
    next: Next,
) -> Response {
    let number = Uuid::now_v7().to_string();
    // The pattern, such as /api/bookings/{id}. What stands in an address can belong to a person.
    let route = route.map_or_else(|| "page".to_owned(), |r| r.as_str().to_owned());
    let method = method(request.method());
    let span = tracing::info_span!("request", number, method, route, venue = other(&venue));
    let start = Instant::now();
    let mut response = next.run(request).instrument(span.clone()).await;
    let seconds = start.elapsed().as_secs_f64();
    let status = response.status().as_u16();
    let labels = [
        ("method", method.to_owned()),
        ("route", route),
        ("status", status.to_string()),
    ];
    metrics::histogram!("http_request_duration_seconds", &labels).record(seconds);
    span.in_scope(|| tracing::info!(status, ms = (seconds * 1000.0).round(), "answered"));
    if let Ok(number) = HeaderValue::from_str(&number) {
        response.headers_mut().insert("x-request-id", number);
    }
    response
}

/// The first venue has no name, and its lines do not say one.
pub fn other(venue: &str) -> Option<&str> {
    Some(venue).filter(|name| !name.is_empty())
}

/// Anyone can make up a method, and each new word would be a new counter.
fn method(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        _ => "other",
    }
}
