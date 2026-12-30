//! The first day (SC-7, FR-43): what is still missing before booking opens, and what may never go missing after that.

use axum::extract::State;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;

use super::{Answer, Change, in_words};
use crate::auth::Me;
use crate::once::Once;
use crate::{App, Problem};

/// `SetupStep` in web/src/lib/api.ts, in the order of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupStep {
    /// All details. The photo is not one of them: until there is one, the page shows a stand-in (A-76).
    Venue,
    Certificate,
    Courts,
    OpeningHours,
    Prices,
    Accounts,
    /// One more person besides the owner who signed in first, clerk or owner. An invitation is enough.
    Staff,
}

impl SetupStep {
    fn name(self) -> &'static str {
        match self {
            Self::Venue => "venue and tax details",
            Self::Certificate => "BIR certificate",
            Self::Courts => "courts",
            Self::OpeningHours => "opening hours",
            Self::Prices => "prices",
            Self::Accounts => "payment accounts",
            Self::Staff => "staff",
        }
    }
}

pub async fn is_open(db: &mut PgConnection) -> sqlx::Result<bool> {
    let opened = sqlx::query_scalar!("select opened_at from venue")
        .fetch_optional(db)
        .await?;
    Ok(opened.flatten().is_some())
}

/// Steps of the first day that are missing. Empty once booking is open.
pub async fn setup_missing(db: &mut PgConnection) -> sqlx::Result<Vec<SetupStep>> {
    if is_open(db).await? {
        return Ok(Vec::new());
    }
    missing(db, None).await
}

async fn missing(db: &mut PgConnection, from: Option<Date>) -> sqlx::Result<Vec<SetupStep>> {
    let have = sqlx::query!(
        r#"select exists (select from venue) as "venue!",
             exists (select from venue where certificate_picture_id is not null) as "certificate!",
             exists (select from court where active) as "courts!",
             exists (select from opening_hours) as "opening_hours!",
             exists (select from price) as "prices!",
             exists (select from payment_account where active) as "accounts!",
             (select count(*) from staff where switched_off_at is null) > 1 as "staff!""#
    )
    .fetch_one(&mut *db)
    .await?;
    let all_priced = unpriced(db, from).await?.is_empty();
    let steps = [
        (have.venue, SetupStep::Venue),
        (have.certificate, SetupStep::Certificate),
        (have.courts, SetupStep::Courts),
        (have.opening_hours, SetupStep::OpeningHours),
        (have.prices && all_priced, SetupStep::Prices),
        (have.accounts, SetupStep::Accounts),
        (have.staff, SetupStep::Staff),
    ];
    let missing = steps.into_iter().filter(|(done, _)| !done);
    Ok(missing.map(|(_, step)| step).collect())
}

/// Open hours without a price, such as "weekday 7 PM". Weekdays need a weekday price, Saturday and Sunday a weekend
/// price, and a marked date a weekend price for the hours of its weekday. Marked dates before `from` no longer count.
async fn unpriced(db: &mut PgConnection, from: Option<Date>) -> sqlx::Result<Vec<String>> {
    let rows = sqlx::query!(
        r#"select need.day_type as "day_type!", need.hour as "hour!" from (
             select case when o.weekday > 5 then 'weekend' else 'weekday' end as day_type, h as hour
             from opening_hours o, generate_series(o.opens::int, o.closes - 1) h
             union
             select 'weekend', h
             from marked_date m join opening_hours o on o.weekday = extract(isodow from m.day),
               generate_series(o.opens::int, o.closes - 1) h
             where $1::date is null or m.day >= $1
           ) need
           where not exists (select from price p where p.day_type = need.day_type and p.hour = need.hour)
           order by 1, 2"#,
        from.map(|day| day.to_sqlx()) as _
    )
    .fetch_all(db)
    .await?;
    let named = rows
        .into_iter()
        .map(|r| format!("{} {}", r.day_type, hour_name(r.hour as u8)));
    Ok(named.collect())
}

/// "7 PM"
pub(super) fn hour_name(hour: u8) -> String {
    rules::words::hour(rules::at_hour(date(2000, 1, 1), hour))
}

/// Opens booking for everyone.
pub async fn finish(State(app): State<App>, Extension(me): Extension<Me>, once: Once) -> Answer {
    let (mut change, done) = Change::begin(&app, &me, once, &()).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let missing = setup_missing(&mut change.tx).await?;
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|step| step.name()).collect();
        let message = format!("Booking stays closed. Still missing: {}.", names.join(", "));
        return Err(Problem::conflict("setup_missing", message).with_data(missing));
    }
    let opened = sqlx::query!(
        "update venue set opened_at = $1 where opened_at is null",
        change.now.to_sqlx()
    )
    .execute(&mut *change.tx)
    .await?;
    let was_open = json!({"open": opened.rows_affected() == 0});
    let is_open = json!({"open": true});
    change
        .finish("booking.opened", in_words(&was_open), in_words(&is_open))
        .await
}

/// Once booking is open, a change that would take away what it stands on is refused with a sentence. People are the
/// exception: the account of someone who leaves has to stop at once, whoever is left (FR-51).
pub(super) async fn stay_complete(db: &mut PgConnection, now: Timestamp) -> Result<(), Problem> {
    if !is_open(db).await? {
        return Ok(());
    }
    let today = Some(rules::day_of(now));
    let mut missing = missing(db, today).await?;
    missing.retain(|step| *step != SetupStep::Staff);
    let sentence = match missing.first() {
        None => return Ok(()),
        Some(SetupStep::Prices) => format!(
            "These open hours would have no price: {}. Set their price first.",
            unpriced(db, today).await?.join(", ")
        ),
        Some(SetupStep::Courts) => "At least one court has to stay switched on.".into(),
        Some(SetupStep::OpeningHours) => "At least one day needs opening hours.".into(),
        Some(SetupStep::Accounts) => {
            "Players need an account to pay to. Add another one before you switch this one off."
                .into()
        }
        Some(step) => format!("The venue is open and cannot be without {}.", step.name()),
    };
    Err(Problem::conflict("setup_missing", sentence).with_data(missing))
}
