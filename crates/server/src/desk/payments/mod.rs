//! Money: payments to check, decisions, reversals, refunds, To settle.
//!
//! Every change is one transaction in this order: the saved answer, if the same request was here before; the lock on
//! the booking; a look at how things stand now; the change with its paper and its email; the log; the answer.

use std::collections::BTreeMap;

use axum::http::Method;
use jiff::Timestamp;
use rules::Money;
use rules::input::{self, Checked};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::check;
use crate::mail::{self, Letter};
use crate::routes::{Routes, Who};
use crate::{App, Problem};

mod decide;
mod queue;
mod record;
mod refund;
mod reverse;
pub mod settle;
pub(super) use record::used_before;
#[cfg(test)]
mod tests;

pub fn routes(routes: Routes) -> Routes {
    routes
        .on(Who::Staff, Method::GET, "/api/staff/desk", queue::desk)
        .on(
            Who::Owner,
            Method::POST,
            "/api/staff/bookings/{code}/reverse",
            reverse::reverse,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/bookings/{code}/refund",
            refund::refund,
        )
        .on(
            Who::Staff,
            Method::GET,
            "/api/staff/payments/{id}",
            record::open,
        )
        .on(
            Who::StaffFile,
            Method::GET,
            "/api/staff/payments/{id}/picture",
            record::picture,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/payments/{id}/reference",
            decide::reference,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/payments/{id}/approve",
            decide::approve,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/payments/{id}/reject",
            decide::reject,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/payments/{id}/take-back",
            decide::take_back,
        )
        .on(
            Who::Staff,
            Method::GET,
            "/api/staff/to-settle",
            settle::list,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/to-settle/{id}/close",
            settle::close,
        )
}

/// A payment and its booking as they stand now.
struct Standing {
    id: Uuid,
    booking: Uuid,
    state: String,
    email: Option<String>,
    court: i32,
    starts_at: Timestamp,
    /// "booking", or "difference" for what was paid at the door.
    purpose: String,
    decision: Option<String>,
    due: Money,
    /// `None` until a person has said how much arrived.
    arrived: Option<Money>,
    /// Sent back so far, over all payments of the booking.
    refunded: Money,
    /// Sent back so far of this payment.
    own_refunded: Money,
    reference_number: Option<String>,
}

/// Locks the booking of a payment and reads both, and then the clock: whoever waited here is decided and dated when
/// the turn comes.
async fn lock(
    app: &App,
    db: &mut PgConnection,
    payment: Uuid,
) -> Result<(Standing, Timestamp), Problem> {
    sqlx::query_scalar!(
        "select b.id from booking b join payment p on p.booking_id = b.id where p.id = $1 for update of b",
        payment
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(Problem::not_found)?;
    // A question of its own: the one above may have waited, and would still see the payment as it was before.
    Ok((standing(db, payment).await?, app.clock.now()))
}

/// The payment that a locked booking was made with. A difference paid at the door is another one.
async fn standing_of(db: &mut PgConnection, booking: Uuid) -> Result<Standing, Problem> {
    let payment = sqlx::query_scalar!(
        "select id from payment where booking_id = $1 and purpose = 'booking'",
        booking
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(|| not_possible("Nothing was paid for this booking."))?;
    Ok(standing(db, payment).await?)
}

/// The caller has locked the booking.
async fn standing(db: &mut PgConnection, payment: Uuid) -> sqlx::Result<Standing> {
    sqlx::query_as!(
        Standing,
        r#"select p.id, b.id as booking, b.state, b.email, b.court_id as court, b.starts_at, p.purpose, p.decision,
             p.amount_due as due, p.amount_arrived as arrived, p.reference_number, p.refunded_total as own_refunded,
             (select sum(o.refunded_total) from payment o where o.booking_id = b.id) as "refunded!"
           from payment p join booking b on b.id = p.booking_id where p.id = $1"#,
        payment
    )
    .fetch_one(db)
    .await
}

/// A step that the way of a booking does not have, such as taking back what was never rejected.
fn not_possible(message: impl Into<String>) -> Problem {
    Problem::conflict("not_possible", message)
}

/// Tells the player, if we have an address.
async fn tell(
    db: &mut PgConnection,
    now: Timestamp,
    p: &Standing,
    kind: &'static str,
    document: Option<Uuid>,
    data: Value,
) -> sqlx::Result<()> {
    let Some(to) = &p.email else { return Ok(()) };
    let letter = Letter {
        kind,
        to,
        booking: Some(p.booking),
        document,
        data,
        ..Default::default()
    };
    mail::queue(db, now, letter).await
}

/// The cleaned value of the only field of a form.
fn needed<T>(field: &'static str, cleaned: Checked<T>) -> Result<T, Problem> {
    cleaned.map_err(|fix| Problem::fields([(field, fix.to_owned())].into()))
}

/// The cleaned value of a field that may stay empty.
fn optional<T>(
    wrong: &mut BTreeMap<&'static str, String>,
    field: &'static str,
    typed: Option<&str>,
    clean: fn(&str) -> Checked<T>,
) -> Option<T> {
    let typed = typed.filter(|text| !text.trim().is_empty())?;
    check(wrong, field, clean(typed))
}
