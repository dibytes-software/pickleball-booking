//! What the counter page asks every 5 seconds. The number of questions to the database is the same for every length.

use axum::Json;
use axum::extract::State;
use jiff::Timestamp;
use jiff::civil::Date;
use rules::Money;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bookings::{self, PAGE, Slot};
use crate::desk::counter::{self, DeskDay};
use crate::error::Asked;
use crate::{App, Problem};

/// `Desk` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct Desk {
    now: Timestamp,
    to_check: Vec<PaymentLine>,
    to_check_total: i64,
    to_settle_total: i64,
    paper_missing_total: i64,
    day: DeskDay,
}

#[derive(Debug, Serialize)]
struct PaymentLine {
    id: Uuid,
    code: String,
    name: String,
    slot: Slot,
    amount_due: Money,
    method: String,
    sent_at: Timestamp,
    urgent: bool,
}

#[derive(Deserialize)]
pub struct Which {
    day: Option<Date>,
}

/// GET /api/staff/desk?day=
pub async fn desk(
    State(app): State<App>,
    Asked(which): Asked<Which>,
) -> Result<Json<Desk>, Problem> {
    let now = app.clock.now();
    let mut db = app.db.acquire().await?;
    let waiting = sqlx::query!(
        "select p.id, p.booking_id, p.amount_due, p.method, p.sent_at
         from booking b join payment p on p.booking_id = b.id and p.purpose = 'booking'
         where b.state = 'to_check' order by b.proof_at, b.id limit $1",
        PAGE as i64
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = waiting.iter().map(|p| p.booking_id).collect();
    let lines = bookings::lines(&mut db, &ids).await?;
    let to_check = waiting.into_iter().zip(lines).map(|(p, b)| {
        let sent_at = p.sent_at.to_jiff();
        PaymentLine {
            id: p.id,
            code: b.code,
            name: b.name,
            // Never changes the order (GV-25).
            urgent: rules::is_urgent(sent_at, b.slot.starts_at, now),
            slot: b.slot,
            amount_due: p.amount_due,
            method: p.method,
            sent_at,
        }
    });
    let to_check = to_check.collect();
    let total = sqlx::query!(
        r#"select (select count(*) from booking where state = 'to_check') as "to_check!",
             (select count(*) from to_settle where closed_at is null) as "to_settle!",
             (select count(*) from booking where paper_needed and paper_number is null) as "paper_missing!""#
    )
    .fetch_one(&mut *db)
    .await?;
    let day = which.day.unwrap_or_else(|| rules::day_of(now));
    Ok(Json(Desk {
        now,
        to_check,
        to_check_total: total.to_check,
        to_settle_total: total.to_settle,
        paper_missing_total: total.paper_missing,
        day: counter::day(&mut db, now, day).await?,
    }))
}
