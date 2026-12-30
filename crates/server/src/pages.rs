//! The pages, built by Vite and carried inside the program.

use axum::body::Body;
use axum::http::{Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

use crate::Problem;

#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist/"]
#[allow_missing = true]
struct Files;

pub async fn serve(method: Method, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        return Problem::not_found().into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        let allow = [(header::ALLOW, "GET, HEAD")];
        return (StatusCode::METHOD_NOT_ALLOWED, allow).into_response();
    }
    answer::<Files>(path)
}

/// A file of the pages, or the page itself: the browser finds out which one from the address.
fn answer<Files: rust_embed::RustEmbed>(path: &str) -> Response {
    if let Some(file) = Files::get(path).filter(|_| path != "index.html") {
        // Vite puts a fingerprint into the names under assets/, so they never change.
        let keep = if path.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "public, max-age=3600"
        };
        let headers = [
            (header::CONTENT_TYPE, file.metadata.mimetype()),
            (header::CACHE_CONTROL, keep),
        ];
        return (headers, Body::from(file.data)).into_response();
    }
    if path.contains('.') {
        return Problem::not_found().into_response();
    }
    match Files::get("index.html") {
        Some(page) => {
            let headers = [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-cache"),
            ];
            (headers, Body::from(page.data)).into_response()
        }
        None => (StatusCode::NOT_FOUND, "The pages are not built.").into_response(),
    }
}
