//! The owner's second step: a code from the authenticator app, or a backup code. Each one counts once.

use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use totp_rs::{Builder, Secret, Totp};

use super::sign_in::wrong_or_locked;
use crate::auth::{self, Me};
use crate::{App, Problem, venue};

const NONCE: usize = 24;
const BACKUP_CODES: usize = 10;

/// Changes to accounts, staff and tax details ask the owner for a fresh code, in the header Second-Step. While the
/// first-day setup is not finished nothing is asked, because no player can see anything yet. The first venue may never
/// open and only look after others: there it is asked for as soon as one was added.
pub async fn second_step(app: &App, me: &Me, headers: &HeaderMap) -> Result<(), Problem> {
    let mut db = app.db.acquire().await?;
    second_step_in(app, &mut db, me, headers).await
}

/// The same as part of a transaction: the code is only used up if everything else is right too.
pub async fn second_step_in(
    app: &App,
    db: &mut PgConnection,
    me: &Me,
    headers: &HeaderMap,
) -> Result<(), Problem> {
    let others = sqlx::query_scalar!(r#"select exists (select from other_venue) as "others!""#);
    if !others.fetch_one(&mut *db).await? && !venue::is_open(db).await? {
        return Ok(());
    }
    let ask = |message: &str| Problem::new(StatusCode::FORBIDDEN, "code_needed", message);
    let typed = headers.get("second-step").and_then(|v| v.to_str().ok());
    let typed = typed.map(str::trim).filter(|typed| !typed.is_empty());
    let typed = typed.ok_or_else(|| ask("Please type the code from your authenticator app."))?;
    let again =
        "This code is not right, or it was used already. Please wait for the next one and type it.";
    take_code(app, db, me.id, typed, ask(again)).await
}

/// Uses a code that someone types with a session or a link. Five wrong ones lock this for 15 minutes.
pub async fn take_code(
    app: &App,
    db: &mut PgConnection,
    staff: i32,
    typed: &str,
    wrong: Problem,
) -> Result<(), Problem> {
    let now = app.clock.now();
    let tries = app.limits.inside.take(staff, now)?;
    match use_code(app, db, staff, typed, now).await? {
        Code::Fresh => {
            app.limits.inside.forget(&staff);
            Ok(())
        }
        Code::UsedBefore => {
            app.limits.inside.give_back(&staff);
            Err(wrong)
        }
        Code::Wrong => Err(wrong_or_locked(tries, wrong)),
    }
}

#[derive(PartialEq)]
pub enum Code {
    Fresh,
    /// The one that the app shows, a second time: somebody clicked twice, and nobody was guessing.
    UsedBefore,
    Wrong,
}

/// Is this a fresh code? It is marked as used in the same step, so two requests cannot both use it.
pub async fn use_code(
    app: &App,
    db: &mut PgConnection,
    staff: i32,
    typed: &str,
    now: Timestamp,
) -> Result<Code, Problem> {
    let sealed = sqlx::query_scalar!("select totp_secret from staff where id = $1", staff)
        .fetch_one(&mut *db)
        .await?;
    let step = match sealed {
        Some(sealed) => step_of(app, staff, &sealed, typed, now)?,
        None => None,
    };
    let used = match step {
        Some(step) => {
            sqlx::query!(
                "update staff set totp_last_step = $2 where id = $1 and totp_last_step < $2",
                staff,
                step
            )
            .execute(db)
            .await?
        }
        None => {
            sqlx::query!(
                "update backup_code set used_at = $3 where staff_id = $1 and code_hash = $2 and used_at is null",
                staff,
                auth::hash(&bare(typed)),
                now.to_sqlx()
            )
            .execute(db)
            .await?
        }
    };
    Ok(match step {
        _ if used.rows_affected() == 1 => Code::Fresh,
        Some(_) => Code::UsedBefore,
        None => Code::Wrong,
    })
}

/// The half minute to which a code belongs, if it is the one of now, the one before or the one after.
pub fn step_of(
    app: &App,
    staff: i32,
    sealed: &[u8],
    typed: &str,
    now: Timestamp,
) -> Result<Option<i64>, Problem> {
    let totp = authenticator(app, staff, sealed, None)?;
    let now = u64::try_from(now.as_second()).unwrap_or_default();
    let step = totp.check(&bare(typed), now);
    Ok(step.and_then(|step| i64::try_from(step).ok()))
}

/// What the authenticator app shows, from the sealed secret. `label`: name of the venue and the person's email.
pub fn authenticator(
    app: &App,
    staff: i32,
    sealed: &[u8],
    label: Option<(&str, &str)>,
) -> Result<Totp, Problem> {
    let key = cipher(&app.settings.secret_key);
    let secret = key.and_then(|key| open(&key, (app, staff), sealed));
    let secret = secret.ok_or_else(|| Problem::broken("SECRET_KEY does not open this secret"))?;
    let mut builder = Builder::new().with_secret(secret);
    if let Some((venue, email)) = label {
        // The address that apps scan puts a colon between the two.
        let without = |text: &str| text.replace(':', " ");
        builder = builder
            .with_issuer(Some(without(venue)))
            .with_account_name(without(email));
    }
    builder
        .build()
        .map_err(|_| Problem::broken("authenticator secret"))
}

/// A new secret for an authenticator app, sealed for this person.
pub fn new_secret(app: &App, staff: i32) -> Result<Vec<u8>, Problem> {
    let secret: [u8; 20] = rand::random();
    let key = cipher(&app.settings.secret_key);
    let sealed = key.and_then(|key| seal(&key, (app, staff), &secret));
    sealed.ok_or_else(|| Problem::broken("SECRET_KEY does not seal"))
}

/// Ten new codes, which replace the old ones. People see them once; the database keeps hashes. A code is 80 random
/// bits, so nobody finds it from its hash.
pub async fn new_backup_codes(db: &mut PgConnection, staff: i32) -> sqlx::Result<Vec<String>> {
    sqlx::query!("delete from backup_code where staff_id = $1", staff)
        .execute(&mut *db)
        .await?;
    let codes: Vec<String> = (0..BACKUP_CODES)
        .map(|_| Secret::from(rand::random::<[u8; 10]>()).to_base32())
        .collect();
    let hashes: Vec<Vec<u8>> = codes.iter().map(|code| auth::hash(code)).collect();
    sqlx::query!(
        "insert into backup_code (staff_id, code_hash) select $1, h from unnest($2::bytea[]) h",
        staff,
        &hashes
    )
    .execute(db)
    .await?;
    let in_fours = |code: String| {
        let signs: Vec<char> = code.chars().collect();
        let parts: Vec<String> = signs.chunks(4).map(|four| four.iter().collect()).collect();
        parts.join("-")
    };
    Ok(codes.into_iter().map(in_fours).collect())
}

/// What someone typed, without spaces and dashes, in capital letters.
fn bare(typed: &str) -> String {
    let signs = typed.chars().filter(char::is_ascii_alphanumeric);
    signs.collect::<String>().to_ascii_uppercase()
}

fn cipher(secret_key: &str) -> Option<XChaCha20Poly1305> {
    let bytes = STANDARD.decode(secret_key).ok()?;
    XChaCha20Poly1305::new_from_slice(&bytes).ok()
}

/// The person's number and the name of the venue are sealed in, so that a secret copied to another account does not open.
/// All venues share the key, and each counts its people from 1. The name of the first venue is empty.
fn sealed_for((app, staff): (&App, i32)) -> Vec<u8> {
    [staff.to_be_bytes().as_slice(), app.name.as_bytes()].concat()
}

fn seal(key: &XChaCha20Poly1305, whose: (&App, i32), secret: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; NONCE] = rand::random();
    let payload = Payload {
        msg: secret,
        aad: &sealed_for(whose),
    };
    let sealed = key.encrypt(&XNonce::from(nonce), payload).ok()?;
    Some([nonce.as_slice(), &sealed].concat())
}

fn open(key: &XChaCha20Poly1305, whose: (&App, i32), sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, sealed) = sealed.split_first_chunk::<NONCE>()?;
    let payload = Payload {
        msg: sealed,
        aad: &sealed_for(whose),
    };
    key.decrypt(&XNonce::from(*nonce), payload).ok()
}

/// Before the start, and each night: SECRET_KEY has to open what is stored. With SECRET_KEY_BEFORE, secrets that the key
/// before has sealed are sealed anew, which is how the key is replaced.
pub async fn check_key(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let (db, settings) = (&app.db, &app.settings);
    let key = cipher(&settings.secret_key).ok_or("SECRET_KEY has to be 32 bytes in base64")?;
    let before = settings.secret_key_before.as_deref().map(cipher);
    let before = match before {
        Some(None) => return Err("SECRET_KEY_BEFORE has to be 32 bytes in base64".into()),
        Some(key) => key,
        None => None,
    };
    let owners = sqlx::query!(
        "select id, totp_secret as \"secret!\" from staff where totp_secret is not null"
    )
    .fetch_all(db)
    .await?;
    for owner in owners {
        if open(&key, (app, owner.id), &owner.secret).is_some() {
            continue;
        }
        let secret = before
            .as_ref()
            .and_then(|key| open(key, (app, owner.id), &owner.secret));
        let sealed = secret.and_then(|secret| seal(&key, (app, owner.id), &secret));
        let sealed = sealed.ok_or(
            "SECRET_KEY does not open the authenticator secrets in the database. Put the right key back, or give the \
             key before as SECRET_KEY_BEFORE",
        )?;
        sqlx::query!(
            "update staff set totp_secret = $2 where id = $1",
            owner.id,
            sealed
        )
        .execute(db)
        .await?;
    }
    // An owner who was invited under the key before gets a new invitation.
    let links = sqlx::query!(
        "select token_hash, staff_id, new_totp_secret as \"secret!\" from staff_link where new_totp_secret is not null"
    )
    .fetch_all(db)
    .await?;
    for link in links {
        if open(&key, (app, link.staff_id), &link.secret).is_none() {
            sqlx::query!(
                "delete from staff_link where token_hash = $1",
                link.token_hash
            )
            .execute(db)
            .await?;
        }
    }
    Ok(())
}
