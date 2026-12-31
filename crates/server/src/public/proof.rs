//! Proof arrives: "When proof arrives" in requirements.md.

use std::collections::BTreeMap;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::multipart::{MultipartError, MultipartRejection};
use axum::extract::{Multipart, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use pictures::{Picture, PictureError};
use rules::input::{self, Keyed};
use rules::{Money, PaymentMethod, ProofTiming};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::booking::player_booking;
use super::hold::{Person, refuse_too_many_hours, take_turns};
use crate::activity::{self, By, Entry};
use crate::auth::{self, Linked};
use crate::desk::payments::settle;
use crate::error::check;
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::people::access::client_address;
use crate::{App, Problem, bookings};

/// The largest picture and a little for the other fields.
pub const MAX_BODY: usize = pictures::MAX_BYTES + 64 * 1024;

/// How long a proof waits for its turn to have the picture opened. A screenshot takes 0.7 seconds and the slowest file
/// about 4, so the ten proofs that one connection may send at once are over before anybody else is turned away. The page
/// waits 120 seconds, and the upload is part of that.
/// ponytail: one line for everybody, a place in it for each connection if several of them ever block it together.
const LONGEST_WAIT: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 45 });

/// The form as it was sent.
#[derive(Default)]
struct Form {
    method: String,
    reference_number: String,
    picture: Bytes,
}

/// The same after every field was checked, and the picture made anew.
struct Proof {
    method: PaymentMethod,
    reference: Keyed,
    picture: Picture,
}

/// What the decision needs to know about the booking.
struct Held {
    id: Uuid,
    state: String,
    court: i32,
    starts_at: Timestamp,
    hold_ends_at: Timestamp,
    total: Money,
    email: Option<String>,
}

pub async fn send(
    State(app): State<App>,
    Extension(Linked(id)): Extension<Linked>,
    headers: HeaderMap,
    once: Once,
    form: Result<Multipart, MultipartRejection>,
) -> Result<Json<Value>, Problem> {
    let form = read(form.map_err(|_| unreadable())?).await?;
    let proof = checked(&app, form).await?;
    // Two late proofs for the same hour would otherwise each lock their own booking and then wait for the other's.
    bookings::sweep(&app).await?;
    let connection = client_address(&app, &headers);
    let mut tx = app.db.begin().await?;
    let person = person(&mut tx, id).await?;
    take_turns(&mut tx, &person, connection).await?;
    let held = lock(&mut tx, id).await?;
    // The clock counts from here, because someone else may have had the booking until now.
    let now = app.clock.now();
    let body = json!({"method": proof.method, "reference_number": proof.reference.value,
        "picture": auth::as_text(&proof.picture.sha256)});
    if let Some(answer) = once.before(&mut tx, now, &body).await? {
        return Ok(Json(answer));
    }
    if !matches!(held.state.as_str(), "held" | "ran_out") {
        let message = "We already have your proof for this booking.";
        return Err(Problem::conflict("already_sent", message));
    }
    let taken_again = keeps_court(&mut tx, now, &held).await?;
    if let Some(hours @ 1..) = taken_again {
        // Like a new hold. Otherwise a hold that ran out would be a way around the limit.
        refuse_too_many_hours(&app, &mut tx, now, &person, connection, hours).await?;
        app.players
            .holds
            .add(connection, id, rules::hold_ends_at(now));
    }
    let has_court = taken_again.is_some();
    save(&mut tx, now, &held, &proof, has_court).await?;
    tell(&mut tx, now, &held, has_court).await?;
    let answer = player_booking(&mut tx, now, id).await?;
    let entry = Entry {
        by: By::Player,
        action: "proof.sent",
        booking: Some(id),
        old: None,
        new: Some(
            json!({"method": proof.method, "amount_due": held.total, "has_court": has_court}),
        ),
        reason: None,
    };
    activity::write(&mut tx, now, entry).await?;
    let answer = once.after(&mut tx, &answer).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

async fn person(db: &mut PgConnection, id: Uuid) -> sqlx::Result<Person> {
    let row = sqlx::query!(
        "select email_key, mobile_key from booking where id = $1",
        id
    )
    .fetch_one(db)
    .await?;
    Ok((
        row.email_key.unwrap_or_default(),
        row.mobile_key.unwrap_or_default(),
    ))
}

async fn lock(db: &mut PgConnection, id: Uuid) -> Result<Held, Problem> {
    let row = sqlx::query!(
        "select state, court_id, starts_at, hold_ends_at, total, email from booking where id = $1 for update",
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(Problem::not_found)?;
    let starts_at = row.starts_at.to_jiff();
    Ok(Held {
        id,
        state: row.state,
        court: row.court_id,
        starts_at,
        // Only sales at the counter have none, and those never take proof.
        hold_ends_at: row.hold_ends_at.map_or(starts_at, |t| t.to_jiff()),
        total: row.total,
        email: row.email,
    })
}

/// "We are checking your payment", also when the court is gone.
async fn tell(
    db: &mut PgConnection,
    now: Timestamp,
    held: &Held,
    has_court: bool,
) -> sqlx::Result<()> {
    let Some(to) = &held.email else {
        return Ok(());
    };
    let why = if has_court { "sent" } else { "slot_gone" };
    let letter = Letter {
        kind: "checking",
        to,
        booking: Some(held.id),
        data: json!({ "why": why }),
        ..Default::default()
    };
    mail::queue(db, now, letter).await
}

fn unreadable() -> Problem {
    let message = "Your proof did not arrive in one piece. Please send it again.";
    Problem::refused("check_fields", message)
}

async fn read(mut form: Multipart) -> Result<Form, Problem> {
    let broken = |e: MultipartError| {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            let sentence = PictureError::TooManyBytes.to_string();
            return Problem::fields(BTreeMap::from([("picture", sentence)]));
        }
        unreadable()
    };
    let mut read = Form::default();
    while let Some(field) = form.next_field().await.map_err(broken)? {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "method" => read.method = field.text().await.map_err(broken)?,
            "reference_number" => read.reference_number = field.text().await.map_err(broken)?,
            "picture" => read.picture = field.bytes().await.map_err(broken)?,
            _ => {}
        }
    }
    Ok(read)
}

async fn checked(app: &App, form: Form) -> Result<Proof, Problem> {
    let mut wrong = BTreeMap::new();
    let method: Option<PaymentMethod> = form.method.parse().ok();
    let method = method.filter(|m| *m != PaymentMethod::Cash);
    let method = method.ok_or("Choose how you paid: GCash, Maya or bank");
    let method = check(&mut wrong, "method", method);
    let reference = input::reference_number(&form.reference_number);
    let reference = check(&mut wrong, "reference_number", reference);
    // Opening the picture costs the most, and players wait in line for it. So a proof that is refused anyway never gets
    // there.
    let is_picture = pictures::look(&form.picture);
    check(&mut wrong, "picture", is_picture);
    if !wrong.is_empty() {
        return Err(Problem::fields(wrong));
    }
    let picture = made_anew(app, form.picture, pictures::take).await?;
    let picture = check(&mut wrong, "picture", picture);
    match (method, reference, picture) {
        (Some(method), Some(reference), Some(picture)) => Ok(Proof {
            method,
            reference,
            picture,
        }),
        _ => Err(Problem::fields(wrong)),
    }
}

/// Opens the picture and saves it as a new one, away from the threads that answer requests and one at a time. Who waits
/// too long is asked to send it again. Nothing is written until then, so the same Idempotency-Key still works.
/// Every picture that is sent to the app goes through here, also those of the settings.
pub async fn made_anew(
    app: &App,
    bytes: Bytes,
    take: impl FnOnce(&[u8]) -> Result<Picture, PictureError> + Send + 'static,
) -> Result<Result<Picture, PictureError>, Problem> {
    let turn = app.players.pictures.clone().acquire_owned();
    let turn = tokio::time::timeout(LONGEST_WAIT, turn).await;
    let turn = turn.map_err(|_| {
        let message =
            "Many players are sending proof right now. Please send yours again in a moment.";
        Problem::new(StatusCode::SERVICE_UNAVAILABLE, "busy", message)
    })?;
    let turn = turn.map_err(|_| Problem::broken("pictures"))?;
    let work = tokio::task::spawn_blocking(move || {
        let picture = take(&bytes);
        drop(turn);
        picture
    });
    work.await.map_err(|_| Problem::broken("picture"))
}

/// In time: the hours stay hers. Late: she gets them back if nobody has them and play has not started. Says how many
/// were taken again, which is 0 in time. `None`: she has no court.
async fn keeps_court(
    db: &mut PgConnection,
    now: Timestamp,
    held: &Held,
) -> sqlx::Result<Option<usize>> {
    // A hold that was ended has lost its hours, whatever its time says: a block ends it early.
    let ends_at = if held.state == "held" {
        held.hold_ends_at
    } else {
        held.hold_ends_at.min(now)
    };
    let taken_again = match rules::proof_timing(now, ends_at, held.starts_at) {
        ProofTiming::InTime => Some(0),
        ProofTiming::Late => {
            let hours = sqlx::query_scalar!(
                "select starts_at from booking_line where booking_id = $1 order by 1",
                held.id
            )
            .fetch_all(&mut *db)
            .await?;
            let hours: Vec<_> = hours.into_iter().map(|h| h.to_jiff()).collect();
            // They are still hers if the hold ended while the proof waited for its turn.
            bookings::free_hours(db, held.id).await?;
            let court = Some(held.court);
            let taken = bookings::take_hours(db, held.id, court, &hours).await?;
            taken.map(|_| hours.len())
        }
        ProofTiming::PlayStarted => None,
    };
    if taken_again.is_none() {
        bookings::free_hours(db, held.id).await?;
    }
    Ok(taken_again)
}

/// The new state, the payment with its picture, and without a court the entry on the "To settle" list.
async fn save(
    db: &mut PgConnection,
    now: Timestamp,
    held: &Held,
    proof: &Proof,
    has_court: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "update booking set state = $2, proof_at = $3, closed_by_venue = closed_by_venue and not $4 where id = $1",
        held.id,
        if has_court { "to_check" } else { "no_court" },
        now.to_sqlx(),
        has_court,
    )
    .execute(&mut *db)
    .await?;
    let payment = Uuid::now_v7();
    let picture = &proof.picture;
    sqlx::query!(
        "insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, arrived_on, sent_at,
           file_hash, picture_print)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        payment,
        held.id,
        proof.method.as_str(),
        proof.reference.value,
        proof.reference.key,
        held.total,
        rules::day_of(now).to_sqlx(),
        now.to_sqlx(),
        &picture.sha256[..],
        picture.fingerprint,
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "insert into screenshot (payment_id, mime, bytes) values ($1, $2, $3)",
        payment,
        picture.mime,
        picture.bytes,
    )
    .execute(&mut *db)
    .await?;
    if !has_court {
        settle::add(db, now, held.id, payment, "slot_gone", held.total).await?;
    }
    Ok(())
}
