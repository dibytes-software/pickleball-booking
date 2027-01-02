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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testkit::{As, Kit};

    async fn with(kit: &Kit, code: &str) -> (StatusCode, Value) {
        let form = json!({"code": code, "name": "Carla", "email": "carla@example.com"});
        kit.post("/api/staff/first", &As::Player, form).await
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_65_only_the_setup_code_makes_the_first_account(db: PgPool) {
        let kit = Kit::empty(db).await;
        for wrong in ["", " ", "made-up", "made-up-setup-code-"] {
            let (status, body) = with(&kit, wrong).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{wrong}");
            assert!(body["fields"]["code"].is_string(), "{body}");
        }
        assert_eq!(kit.count("select count(*) from staff").await, 0);
        let (status, body) = with(&kit, " made-up-setup-code ").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let link = body["link"].as_str().expect("a link");
        assert!(link.contains("/staff/password#"), "{link}");
        // The code is no way around an owner who can sign in.
        sqlx::query("update staff set password_hash = 'made-up', totp_secret = '\\x01'")
            .execute(&kit.admin)
            .await
            .expect("a password");
        let (status, body) = with(&kit, "made-up-setup-code").await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["code"], "owner_exists");
        assert_eq!(kit.count("select count(*) from staff").await, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_65_without_a_setup_code_nothing_opens(db: PgPool) {
        let kit = Kit::empty(db).await.with(|app| {
            let mut settings = (*app.settings).clone();
            settings.setup_code = None;
            app.settings = Arc::new(settings);
        });
        for code in ["", "made-up-setup-code"] {
            assert_eq!(with(&kit, code).await.0, StatusCode::BAD_REQUEST);
        }
        assert_eq!(kit.count("select count(*) from staff").await, 0);
    }
}
