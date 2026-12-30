//! The first day (SC-7, FR-43): what is still missing before booking opens.

use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use sqlx::PgConnection;

/// `SetupStep` in web/src/lib/api.ts, in the order of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupStep {
    Venue,
    Certificate,
    Courts,
    OpeningHours,
    Prices,
    Accounts,
    /// One more person besides the owner who signed in first, clerk or owner. An invitation is enough.
    Staff,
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
    let all_priced = unpriced(db, None).await?.is_empty();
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
