//! At the door: who came, and who did not.

use axum::extract::State;
use axum::{Extension, Json};
use jiff_sqlx::ToSqlx;
use serde_json::Value;

use super::{Change, not_possible};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::error::At;
use crate::once::Once;
use crate::{App, Problem};

/// POST /api/staff/bookings/{code}/missed
pub async fn missed(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let b = &change.line;
    if b.state != "confirmed" {
        return Err(not_possible("Only a confirmed booking can be marked."));
    }
    if b.checked_in_at.is_some() {
        return Err(not_possible("The player is checked in. Undo that first."));
    }
    if b.missed_at.is_some() {
        return Err(not_possible("This is already marked."));
    }
    if !rules::can_mark_missed(b.slot.starts_at, change.now) {
        return Err(not_possible("Play has not started yet."));
    }
    sqlx::query!(
        "update booking set missed_at = $2, missed_by = $3 where id = $1",
        b.id,
        change.now.to_sqlx(),
        me.id
    )
    .execute(&mut *change.tx)
    .await?;
    finish(change, &me, "missed.noted").await
}

/// POST /api/staff/bookings/{code}/undo-missed
pub async fn undo_missed(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    if change.line.missed_at.is_none() {
        return Err(not_possible("This booking is not marked."));
    }
    sqlx::query!(
        "update booking set missed_at = null, missed_by = null where id = $1",
        change.line.id
    )
    .execute(&mut *change.tx)
    .await?;
    finish(change, &me, "missed.undone").await
}

/// The action says it all: there is no other old or new value.
async fn finish(change: Change, me: &Me, action: &'static str) -> Result<Json<Value>, Problem> {
    let entry = Entry {
        by: By::Staff(me),
        action,
        booking: Some(change.line.id),
        old: None,
        new: None,
        reason: None,
    };
    change.finish(me, entry).await
}
