//! The first owner of the installation, whom nobody can invite. Whoever sets up the program knows SETUP_CODE. The same
//! way leads back in when the only owner has lost everything: docs/RUNBOOK.md, part 7.

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use super::first_owner;
use super::sign_in::field;
use crate::{App, Problem};

#[derive(Deserialize)]
pub struct FirstRequest {
    code: String,
    name: String,
    email: String,
}

/// POST /api/staff/first. Only the first venue has this; the others get their first owner on the page "Venues". It takes
/// no Idempotency-Key, whose answer would be kept with the link in it: the same form again makes a new link.
pub async fn first(
    State(app): State<App>,
    Json(form): Json<FirstRequest>,
) -> Result<Json<Value>, Problem> {
    let code = app.settings.setup_code.as_deref();
    let code = code.filter(|_| app.is_first()).unwrap_or_default();
    let typed = form.code.trim();
    if code.is_empty() || !bool::from(code.as_bytes().ct_eq(typed.as_bytes())) {
        let fix = "This is not the setup code. It is the value of SETUP_CODE in the settings of the app at Railway.";
        return Err(field("code", fix));
    }
    let link = first_owner(&app, &form.name, &form.email).await?;
    Ok(Json(json!({ "link": link })))
}
