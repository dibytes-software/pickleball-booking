//! Emails. A change queues them in its own transaction; the worker writes the words, sends and tries again.
//!
//! `letters` has the words and the rule for what is no longer true, `look` the HTML, `send` the way to Resend, `ask` the
//! question whether it has an email already, `reports` what Resend tells us afterwards, `alerts` the two emails that nobody's click causes.

mod alerts;
mod ask;
mod letters;
mod look;
mod reports;
mod send;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

pub use alerts::{todays_bookings, waited_long};
pub use send::send_due;

use axum::http::Method;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::routes::{Routes, Who};

/// One email that a change causes. The words are written when it is sent, from the booking as it stands then.
#[derive(Default)]
pub struct Letter<'a> {
    /// One of the kinds in table `email`, which are the rows of "Emails the app sends".
    pub kind: &'static str,
    pub to: &'a str,
    pub booking: Option<Uuid>,
    /// Set for everything that goes to staff, also when it is about a booking. An email without it goes to the
    /// player, at the address the booking has when it is sent.
    pub staff: Option<i32>,
    /// Goes along as a PDF, with a sentence about it. The email waits until the PDF is made, and is never dropped.
    pub document: Option<Uuid>,
    /// What the words need beyond the booking:
    /// checking: {"why": "sent" | "slot_gone" | "reversed" | "taken_back"}; not_accepted: {"reason", "note"};
    /// closed_court: {"reason", "hours": [the starts that were lost]}; money_back: {"amount", "reference_number", "method"};
    /// set_password: {"purpose": "invite" | "reset", "link": the whole address}; yours: {"reprint": true} when it is
    /// sent again; account_changed and trouble: {"what": whole sentences for the owner, with a full stop};
    /// todays_bookings: {"day"}.
    pub data: Value,
    /// At most one email with this key, ever.
    pub once: Option<String>,
}

pub async fn queue(db: &mut PgConnection, now: Timestamp, letter: Letter<'_>) -> sqlx::Result<()> {
    let data = if letter.data.is_null() {
        Value::Object(Default::default())
    } else {
        letter.data
    };
    sqlx::query!(
        "insert into email (id, kind, to_address, booking_id, staff_id, document_id, data, once, created_at, next_try_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9) on conflict (once) do nothing",
        Uuid::now_v7(),
        letter.kind,
        letter.to,
        letter.booking,
        letter.staff,
        letter.document,
        data,
        letter.once,
        now.to_sqlx(),
    )
    .execute(db)
    .await?;
    Ok(())
}

/// How long the oldest waiting email has waited. The owner is told after 30 minutes ("What is watched").
pub async fn oldest_waiting(db: &PgPool, now: Timestamp) -> sqlx::Result<Option<SignedDuration>> {
    let since = sqlx::query_scalar!("select min(created_at) from email where state = 'waiting'")
        .fetch_one(db)
        .await?;
    Ok(since.map(|since| now.duration_since(since.to_jiff())))
}

pub fn routes(routes: Routes) -> Routes {
    routes.on(Who::Checked, Method::POST, "/hooks/resend", reports::take)
}
