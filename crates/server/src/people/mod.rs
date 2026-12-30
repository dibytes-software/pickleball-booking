//! Signing in, staff, settings, the first-day setup, the log, privacy and the clean-up.

use axum::http::{HeaderMap, StatusCode};

use crate::auth::Me;
use crate::routes::Routes;
use crate::{App, Problem};

pub fn routes(routes: Routes) -> Routes {
    routes
}

/// Changes to accounts, staff and tax details ask the owner for a fresh code, in the header Second-Step.
pub async fn second_step(_app: &App, _me: &Me, _headers: &HeaderMap) -> Result<(), Problem> {
    // TODO(people): compare with the authenticator secret or a backup code; each counts once.
    Err(Problem::new(
        StatusCode::FORBIDDEN,
        "code_needed",
        "Please type the code from your authenticator app.",
    ))
}
