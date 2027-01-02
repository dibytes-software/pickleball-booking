//! Everything in one file needs a fresh code: an open session alone, on an unattended computer or in the hands of a
//! thief, must not give away the data of all players. The browser fetches that file by itself, because it is far too
//! large for the page, and then it cannot send a code. So the page sends the code first and gets a pass for one minute.

use std::time::Duration;

use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use tokio::sync::OwnedMutexGuard;

use crate::auth::Me;
use crate::{App, Problem};

const PASS: &str = "__Host-everything";
const SECONDS: i64 = 60;
/// How often this looks, twice a second, whether the worker has made the last PDFs. It comes round every 2 seconds.
const LOOKS: u32 = 12;

/// POST /api/staff/downloads/everything
pub async fn give(
    State(app): State<App>,
    Extension(me): Extension<Me>,
) -> Result<Response, Problem> {
    drop(only_one(&app)?);
    all_papers_are_there(&app).await?;
    let ends = app.clock.now().as_second() + SECONDS;
    let sign = URL_SAFE_NO_PAD.encode(signed(&app, &me, ends)?.finalize().into_bytes());
    let cookie = format!(
        "{PASS}={ends}.{sign}; Path=/; Max-Age={SECONDS}; Secure; HttpOnly; SameSite=Strict"
    );
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// One download of everything at a time. Each needs its whole size on the disk of this server until the last byte is sent,
/// and the copies of every venue need that disk too.
pub fn only_one(app: &App) -> Result<OwnedMutexGuard<()>, Problem> {
    let says =
        "A download of everything is running already. Wait until it is there, or break it off.";
    let one = app.everything.clone().try_lock_owned();
    one.map_err(|_| Problem::conflict("download_running", says))
}

/// Asked here, because a browser shows no sentence when a download fails.
async fn all_papers_are_there(app: &App) -> Result<(), Problem> {
    let mut missing = 0;
    for look in 0..LOOKS {
        if look > 0 {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        missing = sqlx::query_scalar!(
            r#"select count(*) as "n!" from sales_document d
               where not exists (select from document_file f where f.document_id = d.id)"#
        )
        .fetch_one(&app.db)
        .await?;
        if missing == 0 {
            return Ok(());
        }
    }
    let message = format!(
        "PDFs still missing: {missing}. The file would not hold every invoice, so there is none yet. Try again in a few minutes."
    );
    Err(Problem::conflict("papers_missing", message))
}

pub fn check(app: &App, me: &Me, headers: &HeaderMap) -> Result<(), Problem> {
    let ask = "Please type the code from your authenticator app.";
    let ask = || Problem::new(StatusCode::FORBIDDEN, "code_needed", ask);
    let jar = CookieJar::from_headers(headers);
    let shown = jar.get(PASS).and_then(|pass| pass.value().split_once('.'));
    let (ends, sign) = shown.ok_or_else(ask)?;
    let ends: i64 = ends.parse().map_err(|_| ask())?;
    let sign = URL_SAFE_NO_PAD.decode(sign).map_err(|_| ask())?;
    // Takes the same time for every wrong sign.
    let right = signed(app, me, ends)?.verify_slice(&sign).is_ok();
    if right && app.clock.now().as_second() < ends {
        Ok(())
    } else {
        Err(ask())
    }
}

fn signed(app: &App, me: &Me, ends: i64) -> Result<Hmac<Sha256>, Problem> {
    let mut mac = Hmac::<Sha256>::new_from_slice(app.settings.secret_key.as_bytes())
        .map_err(|_| Problem::broken("pass: the key"))?;
    // All venues share the key, and each counts its people from 1.
    let at = &app.settings.public_url;
    mac.update(format!("everything {at} {} {ends}", me.id).as_bytes());
    Ok(mac)
}
