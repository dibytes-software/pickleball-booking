//! Health pages, counters and logs without personal data.

use axum::http::Method;

use crate::routes::{Routes, Who};

pub fn routes(routes: Routes) -> Routes {
    routes.on(Who::Everyone, Method::GET, "/healthz", || async { "alive" })
}
