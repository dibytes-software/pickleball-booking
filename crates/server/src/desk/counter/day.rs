//! One day of the venue: who has which court when.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::venue::CourtName;
use crate::{Problem, venue};

/// `DeskDay` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct DeskDay {
    pub day: Date,
    pub opens: Option<u8>,
    pub closes: Option<u8>,
    pub courts: Vec<CourtName>,
    pub taken: Vec<DeskHour>,
    pub prices: Vec<HourPrice>,
}

#[derive(Debug, Serialize)]
pub struct HourPrice {
    pub starts_at: Timestamp,
    pub price: Money,
}

#[derive(Debug, Serialize)]
pub struct DeskHour {
    pub starts_at: Timestamp,
    pub court_id: i32,
    /// The state of the booking, or "block".
    pub what: String,
    /// While it is "held".
    pub hold_ends_at: Option<Timestamp>,
    pub code: Option<String>,
    pub name: Option<String>,
    pub checked_in: bool,
    pub missed: bool,
    pub block_id: Option<Uuid>,
    pub reason: Option<String>,
}

pub async fn day(db: &mut PgConnection, now: Timestamp, day: Date) -> Result<DeskDay, Problem> {
    let hours = venue::opening(db).await?.hours(day);
    let prices = venue::prices(db).await?;
    let taken = taken(db, now, day).await?;
    let used: Vec<_> = taken.iter().map(|hour| hour.court_id).collect();
    // A court that was switched off still shows on the days when people played there.
    let courts = sqlx::query_as!(
        CourtName,
        "select id, name from court where active or id = any($1) order by position, id",
        &used
    )
    .fetch_all(db)
    .await?;
    let (opens, closes) = hours.unzip();
    let starts = (opens.unwrap_or(0)..closes.unwrap_or(0)).map(|hour| rules::at_hour(day, hour));
    let prices = starts.filter_map(|starts_at| {
        let price = prices.price(starts_at)?;
        Some(HourPrice { starts_at, price })
    });
    Ok(DeskDay {
        day,
        opens,
        closes,
        courts,
        taken,
        prices: prices.collect(),
    })
}

/// A hold that ran out does not count, whether or not somebody has cleaned it up yet.
async fn taken(db: &mut PgConnection, now: Timestamp, day: Date) -> sqlx::Result<Vec<DeskHour>> {
    let rows = sqlx::query!(
        r#"select h.starts_at, h.court_id, h.block_id, k.reason as "reason?", b.code as "code?", b.name as "name?",
             b.state as "state?", case when b.state = 'held' then b.hold_ends_at end as "hold_ends_at?", b.checked_in_at is not null as "checked_in!", b.missed_at is not null as "missed!"
           from court_hour h left join booking b on b.id = h.booking_id left join block k on k.id = h.block_id
           where h.starts_at >= $1 and h.starts_at < $2 and (b.state is distinct from 'held' or b.hold_ends_at > $3)
           order by h.starts_at, h.court_id"#,
        rules::at_hour(day, 0).to_sqlx(),
        rules::at_hour(day, 24).to_sqlx(),
        now.to_sqlx(),
    )
    .fetch_all(db)
    .await?;
    let hour = rows.into_iter().map(|r| DeskHour {
        starts_at: r.starts_at.to_jiff(),
        court_id: r.court_id,
        what: r.state.unwrap_or_else(|| "block".to_owned()),
        hold_ends_at: r.hold_ends_at.map(|at| at.to_jiff()),
        code: r.code,
        name: r.name,
        checked_in: r.checked_in,
        missed: r.missed,
        block_id: r.block_id,
        reason: r.reason,
    });
    Ok(hour.collect())
}
