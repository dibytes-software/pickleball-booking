//! Email links with which people set their password: an invitation lasts 3 days, a reset 1 hour, each works once.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{INVITATION_LASTS, RESET_LINK_LASTS, input};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::sign_in::{field, take_try, wrong_or_locked};
use super::{codes, passwords, tell_owners};
use crate::activity::{self, By, Entry};
use crate::auth::{self, Me};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem};

#[derive(Clone, Copy, PartialEq)]
pub enum Purpose {
    Invite,
    Reset,
}

impl Purpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::Invite => "invite",
            Self::Reset => "reset",
        }
    }
}

/// A new link. The database keeps only its hash. An owner's invitation offers a new authenticator secret.
pub async fn new_link(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    staff: i32,
    purpose: Purpose,
) -> Result<String, Problem> {
    let token = auth::as_text(&auth::new_secret());
    let role = sqlx::query_scalar!("select role from staff where id = $1", staff)
        .fetch_one(&mut *db)
        .await?;
    let secret = if role == "owner" && purpose == Purpose::Invite {
        Some(codes::new_secret(app, staff)?)
    } else {
        None
    };
    let lasts = match purpose {
        Purpose::Invite => INVITATION_LASTS,
        Purpose::Reset => RESET_LINK_LASTS,
    };
    sqlx::query!(
        "insert into staff_link (token_hash, staff_id, purpose, new_totp_secret, made_at, ends_at)
         values ($1, $2, $3, $4, $5, $6)",
        auth::hash(&token),
        staff,
        purpose.as_str(),
        secret,
        now.to_sqlx(),
        (now + lasts).to_sqlx(),
    )
    .execute(db)
    .await?;
    Ok(format!(
        "{}/staff/password#{token}",
        app.settings.public_url
    ))
}

/// A new link by email. The mail worker writes the words.
pub async fn send_link(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    (staff, email): (i32, &str),
    purpose: Purpose,
) -> Result<(), Problem> {
    let link = new_link(app, db, now, staff, purpose).await?;
    let letter = Letter {
        kind: "set_password",
        to: email,
        staff: Some(staff),
        data: json!({"purpose": purpose.as_str(), "link": link}),
        ..Letter::default()
    };
    mail::queue(db, now, letter).await?;
    Ok(())
}

#[derive(Deserialize, Serialize)]
pub struct ForgotRequest {
    email: String,
}

/// The same answer whether or not anybody has this email. An owner without an authenticator app gets nothing: the
/// email alone must never be enough to become owner. Another owner sends a new invitation.
pub async fn forgot(
    State(app): State<App>,
    once: Once,
    Json(form): Json<ForgotRequest>,
) -> Result<StatusCode, Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if once.before(&mut tx, now, &form).await?.is_some() {
        return Ok(StatusCode::NO_CONTENT);
    }
    // One email a minute, so that nobody can fill someone's mailbox.
    let person = sqlx::query!(
        "select id, email as \"email!\" from staff p where email_key = $1 and switched_off_at is null
           and (role = 'clerk' or totp_secret is not null)
           and not exists (select from staff_link l where l.staff_id = p.id and l.purpose = 'reset' and l.made_at > $2)",
        input::email(&form.email).map(|email| email.key).unwrap_or_default(),
        (now - jiff::SignedDuration::from_mins(1)).to_sqlx(),
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(person) = person {
        send_link(
            &app,
            &mut tx,
            now,
            (person.id, &person.email),
            Purpose::Reset,
        )
        .await?;
    }
    once.after(&mut tx, &()).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An unused link in time, and whose it is.
struct Open {
    token_hash: Vec<u8>,
    purpose: String,
    new_totp_secret: Option<Vec<u8>>,
    staff: i32,
    name: String,
    email: String,
    role: String,
}

impl Open {
    fn is_owner(&self) -> bool {
        self.role == "owner"
    }
}

fn no_link() -> Problem {
    let message = "This link was used already or is too old. Please ask for a new one.";
    Problem::new(StatusCode::NOT_FOUND, "not_found", message)
}

async fn open_link(
    db: &mut PgConnection,
    headers: &HeaderMap,
    now: Timestamp,
) -> Result<Open, Problem> {
    let token = auth::authorization(headers, "Link").ok_or_else(no_link)?;
    sqlx::query_as!(
        Open,
        "select l.token_hash, l.purpose, l.new_totp_secret, p.id as staff, p.name, p.email as \"email!\", p.role
         from staff_link l join staff p on p.id = l.staff_id
         where l.token_hash = $1 and l.used_at is null and l.ends_at > $2
           and p.switched_off_at is null and p.email is not null",
        auth::hash(token),
        now.to_sqlx(),
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(no_link)
}

/// What an invited owner's authenticator app has to know: the address to scan, and the key to type.
async fn new_authenticator(
    app: &App,
    db: &mut PgConnection,
    link: &Open,
) -> Result<Option<(String, String)>, Problem> {
    let Some(sealed) = &link.new_totp_secret else {
        return Ok(None);
    };
    let venue = sqlx::query_scalar!("select trade_name from venue")
        .fetch_optional(db)
        .await?;
    let venue = venue.as_deref().unwrap_or("Court booking");
    let totp = codes::authenticator(app, link.staff, sealed, Some((venue, &link.email)))?;
    let uri = totp.to_url();
    let uri = uri.map_err(|_| Problem::broken("authenticator address"))?;
    Ok(Some((uri, totp.secret().to_base32())))
}

/// GET /api/staff/link/qr.png: the address to scan, as a picture.
pub async fn qr(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<([(HeaderName, &'static str); 2], Vec<u8>), Problem> {
    let mut db = app.db.acquire().await?;
    let link = open_link(&mut db, &headers, app.clock.now()).await?;
    let authenticator = new_authenticator(&app, &mut db, &link).await?;
    let (uri, _) = authenticator.ok_or_else(no_link)?;
    let kind = [
        (header::CONTENT_TYPE, "image/png"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    Ok((kind, papers::qr_png(&uri)))
}

/// GET /api/staff/link
pub async fn look(State(app): State<App>, headers: HeaderMap) -> Result<Json<Value>, Problem> {
    let mut db = app.db.acquire().await?;
    let link = open_link(&mut db, &headers, app.clock.now()).await?;
    let authenticator = new_authenticator(&app, &mut db, &link).await?;
    let authenticator = authenticator.map(|(uri, key)| json!({"uri": uri, "key": key}));
    Ok(Json(json!({
        "purpose": link.purpose,
        "name": link.name,
        "role": link.role,
        "needs_code": link.is_owner() && authenticator.is_none(),
        "authenticator": authenticator,
    })))
}

#[derive(Deserialize, Serialize)]
pub struct UseLinkRequest {
    password: String,
    code: Option<String>,
}

/// POST /api/staff/link: sets the password, and for an invited owner the authenticator app. Every session and every
/// other link of this person ends.
pub async fn use_link(
    State(app): State<App>,
    headers: HeaderMap,
    once: Once,
    Json(form): Json<UseLinkRequest>,
) -> Result<Json<Value>, Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &form).await? {
        return Ok(Json(answer));
    }
    let link = open_link(&mut tx, &headers, now).await?;
    let flaw = passwords::flaw(&mut tx, &form.password, &link.name, &link.email).await?;
    if let Some(fix) = flaw {
        return Err(field("password", fix));
    }
    let typed = form.code.as_deref().unwrap_or_default();
    let step = check_code(&app, &mut tx, &link, typed, now).await?;
    let hash = passwords::new_hash(&form.password).await?;
    // Of two requests at the same moment only one can take the link away.
    let used = sqlx::query!(
        "delete from staff_link where token_hash = $1",
        link.token_hash
    )
    .execute(&mut *tx)
    .await?;
    let set = sqlx::query!(
        "update staff set password_hash = $2, password_set_at = $3, wrong_tries = 0,
           totp_secret = coalesce($4, totp_secret), totp_last_step = coalesce($5, totp_last_step)
         where id = $1 and switched_off_at is null and role = $6",
        link.staff,
        hash,
        now.to_sqlx(),
        link.new_totp_secret,
        step,
        link.role,
    )
    .execute(&mut *tx)
    .await?;
    if used.rows_affected() == 0 || set.rows_affected() == 0 {
        return Err(no_link());
    }
    end_access(&mut tx, link.staff).await?;
    let codes = if link.new_totp_secret.is_some() {
        codes::new_backup_codes(&mut tx, link.staff).await?
    } else {
        Vec::new()
    };
    write_down(&mut tx, now, &link).await?;
    // The codes are shown once and never saved, so the same request sent again answers without them.
    once.after(&mut tx, &json!({"backup_codes": []})).await?;
    tx.commit().await?;
    Ok(Json(json!({"backup_codes": codes})))
}

/// An invited owner proves that the new authenticator app works. A reset never skips the owner's second step.
/// Answers the half minute of the first code, which is used up by this.
async fn check_code(
    app: &App,
    db: &mut PgConnection,
    link: &Open,
    typed: &str,
    now: Timestamp,
) -> Result<Option<i64>, Problem> {
    if !link.is_owner() {
        return Ok(None);
    }
    if typed.trim().is_empty() {
        let fix = "Type the code from your authenticator app";
        return Err(field("code", fix));
    }
    let wrong = field(
        "code",
        "This code is not right, or it was used already. Wait for the next one",
    );
    if let Some(sealed) = &link.new_totp_secret {
        let step = codes::step_of(app, link.staff, sealed, typed, now)?;
        return step.map(Some).ok_or(wrong);
    }
    // Counted outside this transaction, because a refused request takes back everything inside.
    let tries = take_try(&app.db, link.staff, now).await?;
    if !codes::use_code(app, db, link.staff, typed, now).await? {
        return Err(wrong_or_locked(tries, wrong));
    }
    Ok(None)
}

/// Every session and every open link of a person stops working.
pub async fn end_access(db: &mut PgConnection, staff: i32) -> sqlx::Result<()> {
    sqlx::query!("delete from session where staff_id = $1", staff)
        .execute(&mut *db)
        .await?;
    sqlx::query!("delete from staff_link where staff_id = $1", staff)
        .execute(db)
        .await?;
    Ok(())
}

async fn write_down(db: &mut PgConnection, now: Timestamp, link: &Open) -> Result<(), Problem> {
    if link.is_owner() {
        let what = format!(
            "{} set a new password with a link from an email.",
            link.name
        );
        tell_owners(db, now, &what).await?;
    }
    let me = Me {
        id: link.staff,
        name: link.name.clone(),
        role: link.role.clone(),
        password_due: false,
        signed_in_until: now,
    };
    let entry = Entry {
        by: By::Staff(&me),
        action: "staff.password_set",
        booking: None,
        old: None,
        new: Some(json!({"link": link.purpose})),
        reason: None,
    };
    Ok(activity::write(db, now, entry).await?)
}
