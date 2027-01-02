//! The venue photo, the BIR certificate and the QR pictures of payment accounts. A picture is seen by nobody until a
//! setting names it.

use axum::body::Bytes;
use axum::extract::multipart::{MultipartError, MultipartRejection};
use axum::extract::{Multipart, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use super::venue::wrong;
use super::{Answer, Change};
use crate::auth::Me;
use crate::once::Once;
use crate::people::access::client_address;
use crate::public::made_anew;
use crate::{App, Problem};

/// How large each kind may be after it was made anew. The photo is on the first page, which has to load fast.
/// Small print on the certificate has to stay readable.
const USES: [(&str, usize); 3] = [
    ("photo", 100 * 1024),
    ("certificate", 200 * 1024),
    ("account", 100 * 1024),
];

pub async fn add(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    headers: HeaderMap,
    once: Once,
    form: Result<Multipart, MultipartRejection>,
) -> Answer {
    let (picture_use, bytes) = read(form.map_err(|_| unreadable())?).await?;
    let largest = USES.iter().find(|(name, _)| *name == picture_use);
    let (_, largest) =
        *largest.ok_or_else(|| wrong("use", "Choose photo, certificate or account"))?;
    let same = json!({"use": picture_use, "picture": Sha256::digest(&bytes).to_vec()});
    let take = move |bytes: &[u8]| pictures::take_photo(bytes, largest);
    let new = made_anew(client_address(&app, &headers), bytes, take).await?;
    let new = new.map_err(|fix| wrong("picture", fix.to_string()))?;

    let (mut change, done) = Change::begin(&app, &me, once, &same).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let id = Uuid::now_v7();
    let (width, height) = (new.width as i32, new.height as i32);
    sqlx::query!(
        "insert into picture (id, mime, bytes, width, height, made_at) values ($1, $2, $3, $4, $5, $6)",
        id,
        new.mime,
        new.bytes,
        width,
        height,
        change.now.to_sqlx(),
    )
    .execute(&mut *change.tx)
    .await?;
    // Not a change yet. The log gets it with the setting that names this picture.
    change
        .answer(&json!({"id": id, "width": width, "height": height}))
        .await
}

async fn read(mut form: Multipart) -> Result<(String, Bytes), Problem> {
    let mut picture_use = String::new();
    let mut picture = Bytes::new();
    while let Some(field) = form.next_field().await.map_err(broken_off)? {
        match field.name() {
            Some("use") => picture_use = field.text().await.map_err(broken_off)?,
            Some("picture") => picture = field.bytes().await.map_err(broken_off)?,
            _ => {}
        }
    }
    Ok((picture_use, picture))
}

fn broken_off(e: MultipartError) -> Problem {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return wrong("picture", pictures::PictureError::TooManyBytes.to_string());
    }
    unreadable()
}

fn unreadable() -> Problem {
    let message = "The picture did not arrive in one piece. Please send it again.";
    Problem::refused("check_fields", message)
}

/// A setting can only name a picture that was uploaded.
pub(super) async fn must_exist(
    db: &mut PgConnection,
    field: &'static str,
    id: Option<Uuid>,
) -> Result<(), Problem> {
    let Some(id) = id else {
        return Ok(());
    };
    let found = sqlx::query_scalar!("select id from picture where id = $1", id)
        .fetch_optional(db)
        .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(wrong(
            field,
            "This picture is not there. Please upload it again",
        )),
    }
}
