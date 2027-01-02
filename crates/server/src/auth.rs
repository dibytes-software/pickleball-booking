//! Who is asking: a signed-in person, a player with the link of one booking, and from which connection.

use axum::http::{HeaderMap, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{SESSION_IDLE, SESSION_LASTS};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{App, Problem};

/// Browsers take a cookie with this prefix only over HTTPS and only for this very address.
pub const COOKIE: &str = "__Host-session";

/// The person who is signed in.
#[derive(Clone, Debug)]
pub struct Me {
    pub id: i32,
    pub name: String,
    pub role: String,
    pub password_due: bool,
    pub signed_in_until: Timestamp,
}

impl Me {
    pub fn is_owner(&self) -> bool {
        self.role == "owner"
    }
}

/// The booking that a private link opens.
#[derive(Clone, Copy, Debug)]
pub struct Linked(pub Uuid);

pub fn password_due() -> Problem {
    Problem::new(
        StatusCode::FORBIDDEN,
        "password_due",
        "Your password is 30 days old. Please choose a new one.",
    )
}

pub fn not_allowed() -> Problem {
    Problem::new(
        StatusCode::FORBIDDEN,
        "not_allowed",
        "Only the owner can do this.",
    )
}

pub fn sign_in_first() -> Problem {
    Problem::new(StatusCode::UNAUTHORIZED, "sign_in", "Please sign in.")
}

/// A secret for a link or a cookie: 256 random bits.
pub fn new_secret() -> [u8; 32] {
    rand::random()
}

pub fn as_text(secret: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(secret)
}

/// What the database keeps of a cookie or a staff link.
pub fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// What the database keeps of something that can be guessed, such as an internet address: always the same for the same
/// thing at this venue, and without SECRET_KEY nobody can try out what it was made of.
pub fn sign_of(app: &App, what: &str) -> Vec<u8> {
    let key = app.settings.secret_key.as_bytes();
    let mut sign = Hmac::<Sha256>::new_from_slice(key).expect("a key of any length");
    sign.update(format!("sign {} {what}", app.settings.public_url).as_bytes());
    sign.finalize().into_bytes().to_vec()
}

/// The value after "Booking" or "Link" in the Authorization header.
pub fn authorization<'a>(headers: &'a HeaderMap, scheme: &str) -> Option<&'a str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix(scheme)?
        .strip_prefix(' ')
}

/// The private link of a booking as it stands in emails.
pub fn booking_link(app: &App, code: &str, secret: &[u8]) -> String {
    format!(
        "{}/booking#{}",
        app.settings.public_url,
        link_text(code, secret)
    )
}

/// What stands after the # of a private link.
pub fn link_text(code: &str, secret: &[u8]) -> String {
    format!("{code}.{}", as_text(secret))
}

pub async fn linked_booking(app: &App, headers: &HeaderMap) -> Result<Linked, Problem> {
    let parts = authorization(headers, "Booking").and_then(|v| v.split_once('.'));
    let (code, secret) = parts.ok_or_else(Problem::not_found)?;
    let given = URL_SAFE_NO_PAD
        .decode(secret)
        .map_err(|_| Problem::not_found())?;
    let row = sqlx::query!(
        r#"select id, link_secret, $2 = any(old_links) as "replaced!" from booking where code = $1"#,
        code,
        given
    )
    .fetch_optional(&app.db)
    .await?;
    match row {
        Some(r)
            if r.link_secret
                .as_deref()
                .is_some_and(|s| s.ct_eq(&given).into()) =>
        {
            Ok(Linked(r.id))
        }
        // Somebody else may read this, so it never says which address.
        Some(r) if r.replaced => Err(Problem::new(
            StatusCode::GONE,
            "link_replaced",
            "This link was replaced. The new one is in the email to the corrected address. No email? Ask at the desk.",
        )),
        _ => Err(Problem::not_found()),
    }
}

pub fn session_token(headers: &HeaderMap) -> Option<String> {
    let jar = axum_extra::extract::CookieJar::from_headers(headers);
    jar.get(COOKIE).map(|cookie| cookie.value().to_owned())
}

/// The session behind the cookie. Every request of a person counts as use; one that a page repeats by itself
/// ("Background: 1") does not.
pub async fn signed_in(app: &App, headers: &HeaderMap) -> Result<Me, Problem> {
    let token = session_token(headers).ok_or_else(sign_in_first)?;
    session(app, &token, headers.contains_key("background")).await
}

pub async fn session(app: &App, token: &str, background: bool) -> Result<Me, Problem> {
    let now = app.clock.now();
    let row = sqlx::query!(
        "update session s set last_used_at = case when $4 then s.last_used_at else $2 end
         from staff p
         where s.token_hash = $1 and p.id = s.staff_id and p.switched_off_at is null
           and s.signed_in_at > $3 and s.last_used_at > $5
         returning p.id, p.name, p.role, p.password_set_at, s.signed_in_at, s.last_used_at",
        hash(token),
        now.to_sqlx(),
        (now - SESSION_LASTS).to_sqlx(),
        background,
        (now - SESSION_IDLE).to_sqlx(),
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(sign_in_first)?;
    let until =
        (row.signed_in_at.to_jiff() + SESSION_LASTS).min(row.last_used_at.to_jiff() + SESSION_IDLE);
    let due = row
        .password_set_at
        .is_none_or(|set| rules::password_due(set.to_jiff(), now));
    Ok(Me {
        id: row.id,
        name: row.name,
        role: row.role,
        password_due: due,
        signed_in_until: until,
    })
}
