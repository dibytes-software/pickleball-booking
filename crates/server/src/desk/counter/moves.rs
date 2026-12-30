//! A new court or time for a booking. The price stays.

use axum::extract::State;
use axum::{Extension, Json};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::walk_in::taken;
use super::{Change, not_possible};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::bookings::{self, BookingLine};
use crate::error::{At, Sent};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem, venue};

/// `MoveRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct MoveRequest {
    court_id: i32,
    hours: Vec<Timestamp>,
}

/// POST /api/staff/bookings/{code}/move. Also gives a booking on To settle its new time.
pub async fn move_to(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(form): Sent<MoveRequest>,
) -> Result<Json<Value>, Problem> {
    bookings::sweep(&app).await?;
    let mut change = match Change::begin(&app, once, &code, &form).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let (now, b) = (change.now, &change.line);
    let paid = Paid::of(&mut change.tx, b.id).await?;
    paid.may_move(b)?;
    let mut hours = form.hours.clone();
    hours.sort_unstable();
    let opening = venue::opening(&mut change.tx).await?;
    rules::check_move(now, &opening, paid.hours.len(), &hours).map_err(bookings::not_for_sale)?;

    // A booking may move into hours that overlap its own. It takes only the others, and lets go afterwards, so that
    // two bookings that want each other's place get an answer at once.
    let stays = |hour: &Timestamp| {
        b.state == "confirmed" && b.slot.court_id == form.court_id && b.slot.hours.contains(hour)
    };
    let new: Vec<_> = hours.iter().copied().filter(|hour| !stays(hour)).collect();
    if new.is_empty() {
        return Err(not_possible("The booking has this court and time already."));
    }
    let court = bookings::take_hours(&mut change.tx, b.id, Some(form.court_id), &new).await?;
    if court.is_none() {
        change.tx.rollback().await?;
        return Err(taken(&app, now, &hours).await?);
    }
    let state = if paid.approved {
        "confirmed"
    } else {
        "to_check"
    };
    let to = Place {
        court: form.court_id,
        hours: &hours,
        state,
    };
    let email = settle_down(&mut change.tx, b.id, &paid, &to).await?;
    close_entries(&mut change.tx, now, &me, b.id).await?;
    if paid.approved {
        bookings::new_door_code(&mut change.tx, now, b.id).await?;
    }
    if let Some(email) = &email {
        tell(&mut change.tx, now, b.id, email, paid.approved).await?;
    }
    let moved = bookings::lines(&mut change.tx, &[b.id]).await?.pop();
    let entry = Entry {
        by: By::Staff(&me),
        action: "booking.moved",
        booking: Some(b.id),
        old: Some(json!({"court": b.slot.court, "hours": paid.hours, "state": b.state})),
        new: Some(json!({"court": moved.map(|b| b.slot.court), "hours": hours, "state": state})),
        reason: None,
    };
    change.finish(&me, entry).await
}

/// The hours that are paid for and not settled: those the booking has, and those a block took while the money for them
/// still waits on To settle.
pub(super) struct Paid {
    pub hours: Vec<Timestamp>,
    /// They stay with the booking, whatever the new hours cost.
    prices: Vec<Money>,
    /// A late proof without a court was never decided about.
    approved: bool,
    waits: bool,
}

impl Paid {
    pub async fn of(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Self> {
        let rows = sqlx::query!(
            "select l.starts_at, l.price from booking_line l
             where l.booking_id = $1 and (l.lost_at is null or exists (
               select from to_settle t where t.booking_id = l.booking_id and t.closed_at is null
                 and (t.why = 'slot_gone' or (t.why = 'closed_court' and t.created_at = l.lost_at))))
             order by l.starts_at",
            booking
        )
        .fetch_all(&mut *db)
        .await?;
        let money = sqlx::query!(
            r#"select exists (select from payment p where p.booking_id = $1 and p.purpose = 'booking'
                                and p.decision = 'approved') as "approved!",
                 exists (select from to_settle t where t.booking_id = $1 and t.closed_at is null
                           and t.why in ('slot_gone', 'closed_court')) as "waits!""#,
            booking
        )
        .fetch_one(db)
        .await?;
        Ok(Self {
            hours: rows.iter().map(|line| line.starts_at.to_jiff()).collect(),
            prices: rows.iter().map(|line| line.price).collect(),
            approved: money.approved,
            waits: money.waits,
        })
    }

    pub fn may_move(&self, b: &BookingLine) -> Result<(), Problem> {
        match b.state.as_str() {
            "no_court" if self.waits => Ok(()),
            "confirmed" if b.checked_in_at.is_some() => {
                Err(not_possible("The player is checked in. Undo that first."))
            }
            "confirmed" if b.missed_at.is_some() => Err(not_possible(
                "This booking is marked \"Did not come\". Undo that first.",
            )),
            "confirmed" => Ok(()),
            "to_check" => Err(not_possible("Approve or reject the payment first.")),
            _ => Err(not_possible("This booking cannot be moved.")),
        }
    }
}

struct Place<'a> {
    court: i32,
    hours: &'a [Timestamp],
    state: &'static str,
}

/// Lets go of every other court hour and writes down the new place. Gives the email of the player.
async fn settle_down(
    db: &mut PgConnection,
    booking: Uuid,
    paid: &Paid,
    to: &Place<'_>,
) -> Result<Option<String>, Problem> {
    let (Some(first), Some(last)) = (to.hours.first(), to.hours.last()) else {
        return Err(Problem::broken("a move without hours"));
    };
    let new: Vec<_> = to.hours.iter().map(|hour| hour.to_sqlx()).collect();
    sqlx::query!(
        "delete from court_hour where booking_id = $1 and not (court_id = $2 and starts_at = any($3))",
        booking,
        to.court,
        &new
    )
    .execute(&mut *db)
    .await?;
    // An hour that was closed and paid back earlier makes room as well. The log still knows it.
    let old: Vec<_> = paid.hours.iter().map(|hour| hour.to_sqlx()).collect();
    sqlx::query!(
        "delete from booking_line where booking_id = $1 and (starts_at = any($2) or starts_at = any($3))",
        booking,
        &old,
        &new
    )
    .execute(&mut *db)
    .await?;
    bookings::write_lines(db, booking, to.court, to.hours, &paid.prices).await?;
    let email = sqlx::query_scalar!(
        "update booking set court_id = $2, starts_at = $3, ends_at = $4, play_day = $5, state = $6,
           closed_by_venue = false, checked_in_at = null, checked_in_by = null, missed_at = null, missed_by = null
         where id = $1 returning email",
        booking,
        to.court,
        first.to_sqlx(),
        (*last + SignedDuration::from_hours(1)).to_sqlx(),
        rules::day_of(*first).to_sqlx(),
        to.state
    )
    .fetch_one(db)
    .await?;
    Ok(email)
}

/// The money has a court again.
async fn close_entries(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "update to_settle set closed_at = $2, closed_by = $3, closed_how = 'new_time'
         where booking_id = $1 and closed_at is null and why in ('slot_gone', 'closed_court')",
        booking,
        now.to_sqlx(),
        me.id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The new time with a new QR code. While the payment is still to check there is no code yet, and the email says that.
async fn tell(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    to: &str,
    approved: bool,
) -> sqlx::Result<()> {
    let (kind, data) = if approved {
        ("new_time", Value::Null)
    } else {
        ("checking", json!({"why": "sent"}))
    };
    let letter = Letter {
        kind,
        to,
        booking: Some(booking),
        data,
        ..Default::default()
    };
    mail::queue(db, now, letter).await
}
