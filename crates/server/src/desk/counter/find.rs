//! Finding a booking by name, mobile number, booking code or reference number, or by its day.

use axum::Json;
use axum::extract::State;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use rules::input;
use serde::Deserialize;
use uuid::Uuid;

use crate::bookings::{self, BookingLine, PAGE, Page};
use crate::error::Sent;
use crate::{App, Problem};

/// Without a question the list shows the days around today.
const DAYS_BACK: i64 = 7;

#[derive(Deserialize)]
pub struct Question {
    #[serde(default)]
    q: String,
    day: Option<Date>,
    after: Option<String>,
}

/// POST /api/staff/bookings/find. Changes nothing. What is nearest to now comes first, and on a chosen day the earliest.
/// The question is in the body, because the host may keep addresses in its log.
pub async fn find(
    State(app): State<App>,
    Sent(asked): Sent<Question>,
) -> Result<Json<Page<BookingLine>>, Problem> {
    let now = app.clock.now();
    let start = Place {
        near: asked.day.map_or(now, |day| rules::at_hour(day, 0)),
        rows_before: 0,
    };
    let place = asked.after.as_deref().and_then(Place::read);
    let place = place.unwrap_or(start);
    let words = asked.q.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut ids = if words.is_empty() {
        around(&app, now, asked.day, &place).await?
    } else {
        matching(&app, &words, asked.day, &place).await?
    };
    let more = ids.len() > PAGE;
    ids.truncate(PAGE);
    let next = more.then(|| place.next().written());
    let rows = bookings::lines_of(&app.db, &ids).await?;
    Ok(Json(Page { rows, next }))
}

/// Where a page of the list begins. The moment stays the same from page to page, so that the order does too.
struct Place {
    near: Timestamp,
    rows_before: u32,
}

impl Place {
    fn read(text: &str) -> Option<Self> {
        let (near, rows_before) = text.split_once('.')?;
        Some(Self {
            near: Timestamp::from_second(near.parse().ok()?).ok()?,
            rows_before: rows_before.parse().ok()?,
        })
    }

    fn next(&self) -> Self {
        Self {
            near: self.near,
            rows_before: self.rows_before.saturating_add(PAGE as u32),
        }
    }

    fn written(&self) -> String {
        format!("{}.{}", self.near.as_second(), self.rows_before)
    }
}

/// One row more than a page, to see whether there is another. A hold that ran out only shows when somebody looks for it.
async fn around(
    app: &App,
    now: Timestamp,
    day: Option<Date>,
    place: &Place,
) -> sqlx::Result<Vec<Uuid>> {
    let today = rules::day_of(now);
    let first = day.unwrap_or_else(|| today.saturating_sub(DAYS_BACK.days()));
    let last = day.unwrap_or_else(|| today.saturating_add(rules::DAYS_AHEAD.days()));
    sqlx::query_scalar!(
        "select id from booking where play_day between $1 and $2 and state <> 'ran_out'
         order by abs(extract(epoch from starts_at - $3::timestamptz)), id limit $4 offset $5",
        first.to_sqlx(),
        last.to_sqlx(),
        place.near.to_sqlx(),
        PAGE as i64 + 1,
        i64::from(place.rows_before)
    )
    .fetch_all(&app.db)
    .await
}

/// Each way to find somebody uses its own index.
async fn matching(
    app: &App,
    words: &str,
    day: Option<Date>,
    place: &Place,
) -> sqlx::Result<Vec<Uuid>> {
    let number = input::reference_number(words).ok().map(|number| number.key);
    sqlx::query_scalar!(
        r#"with found(id) as (
             select id from booking where name ilike any($1)
             union select id from booking where code = $2
             union select id from booking where mobile_key like $3
             union select booking_id from payment where reference_key = $4)
           select b.id from found join booking b on b.id = found.id
           where $5::date is null or b.play_day = $5
           order by abs(extract(epoch from b.starts_at - $6::timestamptz)), b.id limit $7 offset $8"#,
        &parts_of_a_name(words),
        rules::parse_booking_code(words),
        end_of_a_mobile(words),
        number,
        day.map(|day| day.to_sqlx()),
        place.near.to_sqlx(),
        PAGE as i64 + 1,
        i64::from(place.rows_before)
    )
    .fetch_all(&app.db)
    .await
}

/// The index knows groups of three signs. One or two have to begin a word, because then the space before them counts.
fn parts_of_a_name(words: &str) -> Vec<String> {
    let part = words
        .replace('\\', r"\\")
        .replace('%', r"\%")
        .replace('_', r"\_");
    if words.chars().count() < 3 {
        vec![format!("{part}%"), format!("% {part}%")]
    } else {
        vec![format!("%{part}%")]
    }
}

/// A whole number in any spelling, or its last digits.
fn end_of_a_mobile(words: &str) -> Option<String> {
    if let Ok(whole) = input::mobile(words) {
        return Some(whole.key);
    }
    let digits = words.replace([' ', '-'], "");
    let fits = digits.len() >= 3 && digits.bytes().all(|sign| sign.is_ascii_digit());
    fits.then(|| format!("%{digits}"))
}
