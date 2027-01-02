//! Signing in and out, the lock after five wrong tries, and changing one's own password (FR-53, FR-54).

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{LOCKED_FOR, SESSION_LASTS, WRONG_PASSWORDS, input};
use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};

use super::codes::{self, Code};
use super::passwords;
use crate::activity::{self, By, Entry};
use crate::auth::{self, COOKIE, Me};
use crate::once::Once;
use crate::people::settings::{SetupStep, setup_missing};
use crate::{App, Problem};

#[derive(Deserialize)]
pub struct SignInRequest {
    email: String,
    password: String,
    code: Option<String>,
}

/// `Me` in web/src/lib/api.ts.
#[derive(Serialize)]
pub struct MeAnswer {
    now: Timestamp,
    id: i32,
    name: String,
    role: String,
    password_due: bool,
    signed_in_until: Timestamp,
    setup_missing: Vec<SetupStep>,
    test_copy: bool,
    /// The first venue: its owners also have the page "Venues".
    home: bool,
}

fn refused(code: &'static str, message: &str) -> Problem {
    Problem::new(StatusCode::UNAUTHORIZED, code, message)
}

pub fn locked() -> Problem {
    Problem::new(
        StatusCode::LOCKED,
        "locked",
        "Five wrong tries. Please wait 15 minutes, then try again.",
    )
}

/// The fifth wrong try already says that it has locked.
pub fn wrong_or_locked(tries: i16, wrong: Problem) -> Problem {
    if tries >= WRONG_PASSWORDS {
        tracing::warn!("five wrong tries, an account is locked");
        locked()
    } else {
        wrong
    }
}

/// Counts a try before anything is compared, so that many at the same moment do not slip through together.
/// Answers how many there are now, or "locked" without looking at what was typed.
async fn take_try(db: &PgPool, staff: i32, now: Timestamp) -> Result<i16, Problem> {
    sqlx::query_scalar!(
        "update staff set last_wrong_at = $3,
           wrong_tries = case when wrong_tries >= $2 then 1 else wrong_tries + 1 end
         where id = $1 and (wrong_tries < $2 or last_wrong_at <= $4) returning wrong_tries",
        staff,
        WRONG_PASSWORDS,
        now.to_sqlx(),
        (now - LOCKED_FOR).to_sqlx(),
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(locked)
}

/// The try was right as far as it went. Only signing in completely starts the count anew; otherwise someone who
/// knows the password could try codes for ever.
async fn give_try_back(db: impl PgExecutor<'_>, staff: i32) -> sqlx::Result<()> {
    sqlx::query!(
        "update staff set wrong_tries = greatest(wrong_tries - 1, 0) where id = $1",
        staff
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn sign_in(
    State(app): State<App>,
    Json(form): Json<SignInRequest>,
) -> Result<Response, Problem> {
    let now = app.clock.now();
    let turn = passwords::turn().await?;
    let email = input::email(&form.email).map(|email| email.key);
    let person = sqlx::query!(
        "select id, role, password_hash, totp_secret is not null as \"has_app!\", switched_off_at
         from staff where email_key = $1",
        email.as_deref().unwrap_or_default()
    )
    .fetch_optional(&app.db)
    .await?;
    let tries = match &person {
        Some(person) => take_try(&app.db, person.id, now).await?,
        None => {
            // Asks the database as often as for someone who works here. Nobody has the number 0.
            let _ = take_try(&app.db, 0, now).await;
            let typed = email.as_deref().unwrap_or(&form.email);
            app.limits.strangers.take(auth::hash(typed), now)?
        }
    };
    // An unknown email, a wrong password and a switched-off account take the same time and look the same.
    let hash = person.as_ref().and_then(|p| p.password_hash.as_deref());
    let right = passwords::matches(turn, &form.password, hash).await?;
    let Some(person) = person.filter(|p| right && p.switched_off_at.is_none()) else {
        let wrong = refused("wrong", "The email or the password is not right.");
        return Err(wrong_or_locked(tries, wrong));
    };
    if person.role == "owner" {
        owner_code(&app, person.id, person.has_app, &form, tries, now).await?;
    }
    let hash = person.password_hash.unwrap_or_default();
    let token = new_session(&app, person.id, &person.role, &hash, now).await?;
    let me = auth::session(&app, &token, false).await?;
    let cookie = cookie(&token, SESSION_LASTS.as_secs());
    Ok(([(header::SET_COOKIE, cookie)], Json(view(&app, me).await?)).into_response())
}

async fn owner_code(
    app: &App,
    staff: i32,
    has_app: bool,
    form: &SignInRequest,
    tries: i16,
    now: Timestamp,
) -> Result<(), Problem> {
    let typed = form.code.as_deref().unwrap_or_default().trim();
    if !has_app {
        give_try_back(&app.db, staff).await?;
        let message = "This account has no authenticator app yet. Open the link in your invitation, or ask another \
                       owner for a new one.";
        return Err(Problem::new(StatusCode::FORBIDDEN, "not_allowed", message));
    }
    if typed.is_empty() {
        give_try_back(&app.db, staff).await?;
        let message = "Please type the code from your authenticator app.";
        return Err(refused("code_needed", message));
    }
    let mut db = app.db.acquire().await?;
    let message = "This code is not right, or it was used already. Please wait for the next one.";
    let wrong = refused("code_wrong", message);
    match codes::use_code(app, &mut db, staff, typed, now).await? {
        Code::Fresh => Ok(()),
        Code::UsedBefore => {
            give_try_back(&mut *db, staff).await?;
            Err(wrong)
        }
        Code::Wrong => Err(wrong_or_locked(tries, wrong)),
    }
}

/// One session per person: this one takes the place of the old one, which ends it. A password or a right that was
/// changed a moment ago wins.
async fn new_session(
    app: &App,
    staff: i32,
    role: &str,
    hash: &str,
    now: Timestamp,
) -> Result<String, Problem> {
    let token = auth::as_text(&auth::new_secret());
    let mut tx = app.db.begin().await?;
    let same = sqlx::query!(
        "update staff set wrong_tries = 0
         where id = $1 and role = $2 and password_hash = $3 and switched_off_at is null",
        staff,
        role,
        hash
    )
    .execute(&mut *tx)
    .await?;
    if same.rows_affected() == 0 {
        return Err(refused("wrong", "The email or the password is not right."));
    }
    sqlx::query!(
        "insert into session (staff_id, token_hash, signed_in_at, last_used_at) values ($1, $2, $3, $3)
         on conflict (staff_id) do update set token_hash = $2, signed_in_at = $3, last_used_at = $3",
        staff,
        auth::hash(&token),
        now.to_sqlx(),
    )
    .execute(&mut *tx)
    .await?;
    let among = sqlx::query!(
        "select count(*) filter (where id < $1) as \"place!\", count(*) as \"people!\" from staff
         where email_key is not null",
        staff
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let strangers = &app.limits.strangers;
    strangers.follow(among.place.unsigned_abs(), among.people.unsigned_abs());
    Ok(token)
}

/// Strict is enough although emails link to our pages: the browser leaves the cookie out when it opens the page from
/// an email, but the page itself is the same for everyone. What it then asks the server comes from our own site and
/// carries the cookie.
fn cookie(token: &str, seconds: i64) -> String {
    format!("{COOKIE}={token}; Path=/; Max-Age={seconds}; Secure; HttpOnly; SameSite=Strict")
}

async fn view(app: &App, me: Me) -> Result<MeAnswer, Problem> {
    let mut db = app.db.acquire().await?;
    Ok(MeAnswer {
        now: app.clock.now(),
        id: me.id,
        name: me.name,
        role: me.role,
        password_due: me.password_due,
        signed_in_until: me.signed_in_until,
        setup_missing: setup_missing(&mut db, app.clock.now()).await?,
        test_copy: app.settings.test_copy,
        home: app.is_first(),
    })
}

pub async fn me(
    State(app): State<App>,
    Extension(me): Extension<Me>,
) -> Result<Json<MeAnswer>, Problem> {
    view(&app, me).await.map(Json)
}

/// Everyone may: without a session there is nothing to end, and the page gets the same answer.
pub async fn sign_out(State(app): State<App>, headers: HeaderMap) -> Result<Response, Problem> {
    if let Some(token) = auth::session_token(&headers) {
        sqlx::query!(
            "delete from session where token_hash = $1",
            auth::hash(&token)
        )
        .execute(&app.db)
        .await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, cookie("", 0))],
    )
        .into_response())
}

#[derive(Deserialize, Serialize)]
pub struct ChangePasswordRequest {
    old_password: String,
    new_password: String,
}

pub fn field(name: &'static str, fix: &str) -> Problem {
    Problem::fields(BTreeMap::from([(name, fix.to_owned())]))
}

/// The session goes on with a new cookie. The one of before ends, because somebody else may have it, and so do all
/// links to set a password. If the answer gets lost on the way, the person signs in with the new password.
/// Everything goes through the one connection of the transaction: requests that hold one and wait for another could
/// together use up all of them.
pub async fn change_password(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    headers: HeaderMap,
    once: Once,
    Json(form): Json<ChangePasswordRequest>,
) -> Result<Response, Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if once.before(&mut tx, now, &form).await?.is_some() {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let person = sqlx::query!(
        "select email, password_hash from staff where id = $1",
        me.id
    )
    .fetch_one(&mut *tx)
    .await?;
    let email = person.email.unwrap_or_default();
    if let Some(fix) = passwords::flaw(&mut tx, &form.new_password, &me.name, &email).await? {
        return Err(field("new_password", fix));
    }
    if form.new_password == form.old_password {
        return Err(field("new_password", "Choose a password that is new"));
    }
    let turn = passwords::turn().await?;
    let tries = app.limits.inside.take(me.id, now)?;
    let old = person.password_hash.as_deref();
    if !passwords::matches(turn, &form.old_password, old).await? {
        let wrong = field("old_password", "This is not your password");
        return Err(wrong_or_locked(tries, wrong));
    }
    app.limits.inside.give_back(&me.id);
    if me.is_owner() {
        codes::second_step_in(&app, &mut tx, &me, &headers).await?;
    }
    let hash = passwords::new_hash(&form.new_password).await?;
    let same = sqlx::query!(
        "update staff set password_hash = $2, password_set_at = $3
         where id = $1 and password_hash = $4 and switched_off_at is null",
        me.id,
        hash,
        now.to_sqlx(),
        person.password_hash
    )
    .execute(&mut *tx)
    .await?;
    if same.rows_affected() == 0 {
        return Err(field("old_password", "This is not your password"));
    }
    let token = auth::as_text(&auth::new_secret());
    let before = auth::session_token(&headers).unwrap_or_default();
    let session = sqlx::query!(
        "update session set token_hash = $2 where token_hash = $1",
        auth::hash(&before),
        auth::hash(&token)
    )
    .execute(&mut *tx)
    .await?;
    // It ended a moment ago, so whoever asks is not signed in any more.
    if session.rows_affected() == 0 {
        return Err(auth::sign_in_first());
    }
    sqlx::query!("delete from staff_link where staff_id = $1", me.id)
        .execute(&mut *tx)
        .await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "staff.password_set",
        booking: None,
        old: None,
        new: None,
        reason: None,
    };
    activity::write(&mut tx, now, entry).await?;
    once.after(&mut tx, &()).await?;
    tx.commit().await?;
    let cookie = cookie(&token, SESSION_LASTS.as_secs());
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}
