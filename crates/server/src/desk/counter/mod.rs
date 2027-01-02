//! Courts: the day, walk-ins, blocks, moves, the door, finding a booking.

use axum::extract::State;
use axum::http::Method;
use axum::{Extension, Json};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;
use sqlx::{Postgres, Transaction};

use crate::activity::{self, Entry};
use crate::auth::Me;
use crate::bookings::{self, BookingLine};
use crate::error::At;
use crate::once::Once;
use crate::routes::{Routes, Who};
use crate::{App, Problem};

mod blocks;
mod contact;
mod day;
mod door;
mod find;
mod moves;
mod record;
#[cfg(test)]
mod tests;
mod walk_in;

pub use day::{DeskDay, DeskHour, HourPrice, day};
pub use record::{
    BookingRecord, Closed, EmailLine, PaymentOfBooking, SettleLine, record, settle_lines,
};
pub use walk_in::{Paper, cite};

pub fn routes(routes: Routes) -> Routes {
    use Who::Staff;
    const GET: Method = Method::GET;
    const POST: Method = Method::POST;
    routes
        .on(Staff, POST, "/api/staff/bookings/find", find::find)
        .on(Staff, GET, "/api/staff/bookings/{code}", open)
        .on(Staff, POST, "/api/staff/blocks/look", blocks::look)
        .on(Staff, GET, "/api/staff/blocks", blocks::list)
        .on(Staff, POST, "/api/staff/blocks", blocks::make)
        .on(Staff, GET, "/api/staff/blocks/{id}", blocks::one)
        .on(Staff, Method::PUT, "/api/staff/blocks/{id}", blocks::change)
        .on(
            Staff,
            Method::DELETE,
            "/api/staff/blocks/{id}",
            blocks::remove,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/move",
            moves::move_to,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/contact",
            contact::correct,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/send-again",
            contact::send_again,
        )
        .on(Staff, POST, "/api/staff/quote", walk_in::quote)
        .on(Staff, POST, "/api/staff/walk-ins", walk_in::enter)
        .on(Staff, POST, "/api/staff/check-in", door::check_in)
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/no-card",
            door::no_card,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/undo-check-in",
            door::undo_check_in,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/missed",
            door::missed,
        )
        .on(
            Staff,
            POST,
            "/api/staff/bookings/{code}/undo-missed",
            door::undo_missed,
        )
}

/// GET /api/staff/bookings/{code}
async fn open(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
) -> Result<Json<BookingRecord>, Problem> {
    let mut db = app.db.acquire().await?;
    let id = sqlx::query_scalar!("select id from booking where code = $1", code)
        .fetch_optional(&mut *db)
        .await?
        .ok_or_else(Problem::not_found)?;
    Ok(Json(record(&mut db, app.clock.now(), &me, id).await?))
}

/// One change to one booking, all of it in one transaction: `begin`, look at `line` again, act, `finish`.
pub struct Change {
    pub tx: Transaction<'static, Postgres>,
    /// Read after the wait for the lock.
    pub now: Timestamp,
    /// The booking as it stands now. It is locked until the end.
    pub line: BookingLine,
    once: Once,
}

impl Change {
    /// The inner error is the saved answer: the same request was here before, so there is nothing to do.
    pub async fn begin(
        app: &App,
        once: Once,
        code: &str,
        body: &impl Serialize,
    ) -> Result<Result<Self, Json<Value>>, Problem> {
        let mut tx = app.db.begin().await?;
        if let Some(answer) = once.before(&mut tx, app.clock.now(), body).await? {
            return Ok(Err(Json(answer)));
        }
        let id = bookings::lock(&mut tx, code).await?;
        let line = bookings::lines(&mut tx, &[id]).await?.pop();
        Ok(Ok(Self {
            tx,
            now: app.clock.now(),
            line: line.ok_or_else(Problem::not_found)?,
            once,
        }))
    }

    /// Writes the log, saves the answer and commits. The answer is the booking as it is now.
    pub async fn finish(mut self, me: &Me, entry: Entry<'_>) -> Result<Json<Value>, Problem> {
        activity::write(&mut self.tx, self.now, entry).await?;
        let record = record(&mut self.tx, self.now, me, self.line.id).await?;
        let answer = self.once.after(&mut self.tx, &record).await?;
        self.tx.commit().await?;
        Ok(Json(answer))
    }
}

/// A step that this booking does not have as things stand. The message says why.
fn not_possible(message: &str) -> Problem {
    Problem::conflict("not_possible", message)
}
