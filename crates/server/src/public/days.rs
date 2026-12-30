//! The free hours of one day.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use rules::{Money, Opening, PriceList, at_hour};
use serde::Serialize;
use sqlx::PgConnection;

use super::about::last_day;
use crate::venue::{self, CourtName};
use crate::{App, Problem};

/// `DayView` in web/src/lib/api.ts.
#[derive(Serialize)]
pub struct DayView {
    now: Timestamp,
    day: Date,
    closed: Option<&'static str>,
    courts: Vec<CourtName>,
    hours: Vec<Hour>,
    next_free_day: Option<Date>,
}

#[derive(Serialize)]
struct Hour {
    starts_at: Timestamp,
    price: Money,
    bookable: bool,
    /// Empty for an hour that has started.
    free_courts: Vec<i32>,
}

/// The courts that someone has in one hour, and those of them that are blocked.
struct Taken {
    courts: Vec<i32>,
    blocked: Vec<i32>,
}

type TakenHours = HashMap<Timestamp, Taken>;

pub async fn day(
    State(app): State<App>,
    Path(day): Path<String>,
) -> Result<Json<DayView>, Problem> {
    let day: Date = day.parse().map_err(|_| Problem::not_found())?;
    let now = app.clock.now();
    let mut db = app.db.acquire().await?;
    venue::must_be_open(&mut db).await?;
    if day < rules::day_of(now) || day > last_day(now) {
        let most = rules::DAYS_AHEAD;
        let message = format!("You can book from today up to {most} days ahead.");
        return Err(Problem::refused("outside", message));
    }
    Ok(Json(view(&mut db, now, day).await?))
}

/// Always the same few questions to the database, however much is booked. Only a day without a free hour asks once
/// more, for all the days after it.
pub async fn view(db: &mut PgConnection, now: Timestamp, day: Date) -> sqlx::Result<DayView> {
    let plan = Plan {
        now,
        courts: venue::courts(db).await?,
        opening: venue::opening(db).await?,
        prices: venue::prices(db).await?,
    };
    let taken = taken_hours(db, now, day, day).await?;
    let hours = plan.hours(day, &taken);
    let is_free = |hours: &[Hour]| hours.iter().any(|h| h.bookable);
    let next_free_day = if is_free(&hours) {
        None
    } else {
        let (next, last) = (day.saturating_add(1.day()), last_day(now));
        let later = taken_hours(db, now, next, last).await?;
        next.series(1.day())
            .take_while(|d| *d <= last)
            .find(|d| is_free(&plan.hours(*d, &later)))
    };
    Ok(DayView {
        now,
        day,
        closed: plan.closed(day, &hours, &taken),
        hours,
        next_free_day,
        courts: plan.courts,
    })
}

struct Plan {
    now: Timestamp,
    courts: Vec<CourtName>,
    opening: Opening,
    prices: PriceList,
}

impl Plan {
    /// Every opening hour of a day. One without a price cannot be sold and is left out.
    fn hours(&self, day: Date, taken: &TakenHours) -> Vec<Hour> {
        let (opens, closes) = self.opening.hours(day).unwrap_or_default();
        let hour = |hour: u8| {
            let starts_at = at_hour(day, hour);
            let taken = taken.get(&starts_at);
            let is_free = |court: &i32| taken.is_none_or(|t| !t.courts.contains(court));
            let free_courts: Vec<i32> = if self.now < starts_at {
                self.courts.iter().map(|c| c.id).filter(is_free).collect()
            } else {
                Vec::new()
            };
            Some(Hour {
                starts_at,
                price: self.prices.price(starts_at)?,
                bookable: !free_courts.is_empty(),
                free_courts,
            })
        };
        (opens..closes).filter_map(hour).collect()
    }

    fn closed(&self, day: Date, hours: &[Hour], taken: &TakenHours) -> Option<&'static str> {
        if self.opening.hours(day).is_none() {
            return Some("no_hours");
        }
        let mut coming = hours.iter().filter(|h| self.now < h.starts_at).peekable();
        coming.peek()?;
        let all_blocked = |hour: &Hour| {
            let taken = taken.get(&hour.starts_at);
            taken.is_some_and(|t| self.courts.iter().all(|c| t.blocked.contains(&c.id)))
        };
        coming.all(all_blocked).then_some("blocked")
    }
}

/// Everything that is taken from the first to the last day. A hold whose time is over counts as free, whether or not
/// it was tidied up.
async fn taken_hours(
    db: &mut PgConnection,
    now: Timestamp,
    first: Date,
    last: Date,
) -> sqlx::Result<TakenHours> {
    let rows = sqlx::query!(
        r#"select h.starts_at, array_agg(h.court_id) as "courts!",
             coalesce(array_agg(h.court_id) filter (where h.block_id is not null), '{}') as "blocked!"
           from court_hour h
           where h.starts_at >= $1 and h.starts_at < $2 and not exists (
             select from booking b where b.id = h.booking_id and b.state = 'held' and b.hold_ends_at <= $3)
           group by h.starts_at"#,
        at_hour(first, 0).to_sqlx(),
        at_hour(last, 24).to_sqlx(),
        now.to_sqlx(),
    )
    .fetch_all(db)
    .await?;
    let taken = rows.into_iter().map(|r| {
        let taken = Taken {
            courts: r.courts,
            blocked: r.blocked,
        };
        (r.starts_at.to_jiff(), taken)
    });
    Ok(taken.collect())
}
