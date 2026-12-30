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
    if path.contains('.') && path != "index.html" {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A page, a script and a text file.
    #[derive(rust_embed::RustEmbed)]
    #[folder = "tests/pages/"]
    struct Few;

    #[tokio::test]
    async fn pages_files_and_what_is_missing() {
        let page = "text/html; charset=utf-8";
        let for_ever = "public, max-age=31536000, immutable";
        for (path, status, kind, keep) in [
            ("", 200, page, "no-cache"),
            ("index.html", 200, page, "no-cache"),
            ("staff/password", 200, page, "no-cache"),
            ("assets/app-1a2b.js", 200, "text/javascript", for_ever),
            ("robots.txt", 200, "text/plain", "public, max-age=3600"),
            // An old page asks for a script that the new version does not have: not the page in its place.
            ("assets/app-0000.js", 404, "application/json", ""),
            ("../Cargo.toml", 404, "application/json", ""),
        ] {
            let answer = answer::<Few>(path);
            assert_eq!(answer.status().as_u16(), status, "{path}");
            let of = |name| {
                let value = answer.headers().get(name);
                value.map_or("", |v| v.to_str().expect("text"))
            };
            assert!(of(header::CONTENT_TYPE).starts_with(kind), "{path}");
            assert_eq!(of(header::CACHE_CONTROL), keep, "{path}");
        }
        for (method, path, status) in [
            (Method::GET, "/api", 404),
            (Method::GET, "/api/nothing", 404),
            (Method::POST, "/about", 405),
        ] {
            let answer = serve(method, Uri::from_static(path)).await;
            assert_eq!(answer.status().as_u16(), status, "{path}");
        }
    }
}
