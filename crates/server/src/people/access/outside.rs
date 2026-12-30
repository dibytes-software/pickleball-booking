//! What stands around every request: HTTPS, limits, the check that it comes from our own pages, a time limit, and
//! headers that tell browsers what a page may do (NFR-19, NFR-20).

use std::any::Any;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Redirect, Response};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tracing::Instrument;
use uuid::Uuid;

use super::limits::client_address;
use crate::{App, Problem};

/// The only request that changes something and does not come from our pages: Resend reports what became of an email.
/// It is signed, and the handler checks that.
const DELIVERY_REPORTS: &str = "/api/mail/reports";

/// Scripts, styles, fonts and connections only from our own address, nothing written into the page itself. Pictures
/// also from memory: the player's own screenshot before it is sent, and files that a page fetched with its link.
const CONTENT_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; \
    img-src 'self' data: blob:; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'self'; \
    frame-ancestors 'none'";

const HEADERS: [(&str, &str); 8] = [
    ("content-security-policy", CONTENT_POLICY),
    (
        "strict-transport-security",
        "max-age=31536000; includeSubDomains",
    ),
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    // Private links must not travel to other sites.
    ("referrer-policy", "no-referrer"),
    // The camera reads QR codes at the door.
    (
        "permissions-policy",
        "camera=(self), microphone=(), geolocation=(), payment=(), usb=()",
    ),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
];

pub fn around(app: &App, inside: Router<App>) -> Router<App> {
    inside
        .layer(CatchPanicLayer::custom(panicked))
        .layer(from_fn_with_state(app.clone(), outside))
        .layer(CompressionLayer::new())
}

/// The details of a panic can quote what people typed, so they go nowhere.
fn panicked(_: Box<dyn Any + Send>) -> Response {
    Problem::broken("panic").into_response()
}

async fn outside(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let id = Uuid::now_v7().to_string();
    let span = tracing::info_span!("request", id);
    let id = HeaderValue::try_from(id).expect("a UUID fits");
    request.headers_mut().insert("x-request-id", id.clone());
    let for_program = request.uri().path().starts_with("/api/");
    let time = time_limit(request.uri().path());
    let admitted = admit(&app, &request);
    let answer = async {
        match admitted {
            Ok(()) => tokio::time::timeout(time, next.run(request))
                .await
                .unwrap_or_else(|_| Problem::broken("time limit").into_response()),
            Err(refused) => *refused,
        }
    };
    let mut response = answer.instrument(span).await;
    if for_program {
        in_our_form(&mut response);
    }
    let headers = response.headers_mut();
    // Private data is never stored on the way. Public pictures and the files of the pages set their own.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    for (name, value) in HEADERS {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    headers.insert("x-request-id", id);
    response
}

/// Uploads and downloads may take long on a phone.
fn time_limit(path: &str) -> Duration {
    let long = path == "/api/booking/proof"
        || path == "/api/staff/settings/pictures"
        || path.starts_with("/api/staff/downloads/");
    Duration::from_secs(if long { 300 } else { 30 })
}

/// The box keeps the usual answer, which is nothing, small.
fn admit(app: &App, request: &Request) -> Result<(), Box<Response>> {
    let (method, headers) = (request.method(), request.headers());
    let path = request.uri().path();
    let says = |name: &str| headers.get(name).map(HeaderValue::as_bytes);
    // The host takes plain HTTP and says so. Nobody else can set this header.
    if says("x-forwarded-proto") == Some(b"http") {
        let rest = request.uri().path_and_query().map_or("/", |p| p.as_str());
        let there = format!("{}{rest}", app.settings.public_url);
        return Err(Box::new(Redirect::permanent(&there).into_response()));
    }
    let from = client_address(app, headers);
    if let Err(seconds) = app.limits.take(method, path, from) {
        let message = "Too many tries, wait a minute";
        let problem = Problem::new(StatusCode::TOO_MANY_REQUESTS, "too_many", message);
        let wait = [(header::RETRY_AFTER, seconds)];
        return Err(Box::new((wait, problem).into_response()));
    }
    // Browsers name the page that sends a change, and no page can leave that out or make it up.
    let changes = !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
    let ours = says("origin") == Some(app.settings.public_url.as_bytes())
        && says("sec-fetch-site").is_none_or(|site| site == b"same-origin");
    if changes && !ours && path != DELIVERY_REPORTS {
        let message = "This did not come from our own page. Please load the page again.";
        let problem = Problem::new(StatusCode::FORBIDDEN, "not_allowed", message);
        return Err(Box::new(problem.into_response()));
    }
    Ok(())
}

/// Refusals that the framework itself writes, such as a wrong method, a body that is no JSON or one that is too
/// big, get the shape that pages expect. The framework's own words can quote what was sent.
fn in_our_form(response: &mut Response) {
    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"application/json"));
    if is_json || !response.status().is_client_error() {
        return;
    }
    let problem = match response.status() {
        status @ (StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED) => {
            Problem::new(status, "not_found", "Not found")
        }
        status @ StatusCode::PAYLOAD_TOO_LARGE => {
            Problem::new(status, "too_big", "This is too big to send.")
        }
        _ => Problem::refused(
            "check_fields",
            "Something in this form is missing or has the wrong form. Please check it.",
        ),
    };
    let (parts, body): (_, Body) = problem.into_response().into_parts();
    *response.status_mut() = parts.status;
    *response.body_mut() = body;
    response.headers_mut().remove(header::CONTENT_LENGTH);
    response.headers_mut().extend(parts.headers);
}
