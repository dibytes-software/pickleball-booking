//! Health pages, counters and logs without personal data (NFR-24 to NFR-27).

mod counters;
pub mod logs;
#[cfg(test)]
pub(crate) mod tests;
pub mod watcher;

use std::collections::BTreeMap;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, header};
use futures_util::future::join_all;
use jiff_sqlx::ToSqlx;
use subtle::ConstantTimeEq;

use crate::routes::{Routes, Who};
use crate::{App, Problem};

/// A health page answers quickly or says no.
const PATIENCE: Duration = Duration::from_secs(3);
/// More than this between the clocks of the database and of this server is reported.
const CLOCKS_MAY_DIFFER_S: f64 = 2.0;

pub fn routes(routes: Routes) -> Routes {
    routes
        .on(Who::Everyone, Method::GET, "/healthz", || async { "alive" })
        .on(Who::Everyone, Method::GET, "/readyz", ready)
        .on(Who::Checked, Method::GET, "/metrics", metrics)
}

/// Yes when the database answers and has every table change this version needs.
async fn ready(State(app): State<App>) -> (StatusCode, &'static str) {
    let done = sqlx::query_scalar::<_, i64>("select version from _sqlx_migrations where success");
    match tokio::time::timeout(PATIENCE, done.fetch_all(&app.db)).await {
        Ok(Ok(done)) if crate::MIGRATIONS.iter().all(|m| done.contains(&m.version)) => {
            (StatusCode::OK, "ready")
        }
        Ok(Ok(_)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "the tables are not up to date",
        ),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            "the database does not answer",
        ),
    }
}

/// Counters in the format of Prometheus. Not public: `Authorization: Bearer <METRICS_TOKEN>`.
async fn metrics(State(app): State<App>, headers: HeaderMap) -> Result<String, Problem> {
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !bool::from(
        given
            .as_bytes()
            .ct_eq(app.settings.metrics_token.as_bytes()),
    ) {
        return Err(Problem::not_found());
    }
    let answers = measure(&app).await;
    ::metrics::gauge!("database_answers").set(f64::from(u8::from(answers)));
    Ok(counters::handle().render())
}

/// What only the database of a venue knows: things that wait, and the age of each kind of copy.
struct Waiting {
    payments: i64,
    emails: i64,
    oldest_email: f64,
    copies: Vec<(String, f64)>,
}

/// What waits is counted over all venues, and of everything that grows old the oldest counts. False: a database has not
/// answered. Then the others count alone.
async fn measure(app: &App) -> bool {
    let asked = app.all().iter();
    let asked = asked.map(|venue| tokio::time::timeout(PATIENCE, waiting(venue)));
    let told = join_all(asked).await.into_iter().flatten().flatten();
    let told: Vec<Waiting> = told.collect();
    if !told.is_empty() {
        let payments: i64 = told.iter().map(|venue| venue.payments).sum();
        let emails: i64 = told.iter().map(|venue| venue.emails).sum();
        let oldest = told.iter().map(|venue| venue.oldest_email);
        ::metrics::gauge!("payments_waiting").set(payments as f64);
        ::metrics::gauge!("emails_waiting").set(emails as f64);
        ::metrics::gauge!("email_oldest_waiting_seconds").set(oldest.fold(0.0, f64::max));
    }
    let mut ages = BTreeMap::<&str, f64>::new();
    for (kind, its_age) in told.iter().flat_map(|venue| &venue.copies) {
        let age = ages.entry(kind).or_insert(*its_age);
        *age = age.max(*its_age);
    }
    for (copy, age) in ages {
        ::metrics::gauge!("copy_age_seconds", "copy" => copy.to_owned()).set(age);
    }
    told.len() == app.all().len()
}

async fn waiting(venue: &App) -> sqlx::Result<Waiting> {
    let now = venue.clock.now();
    let waiting = sqlx::query!(
        r#"select (select count(*) from booking where state = 'to_check') as "payments!",
             (select count(*) from email where state = 'waiting') as "emails!",
             coalesce((select extract(epoch from $1 - min(created_at))::float8 from email where state = 'waiting'), 0)
               as "oldest_email!""#,
        now.to_sqlx()
    )
    .fetch_one(&venue.db)
    .await?;
    let copies = sqlx::query!(
        r#"select kind, extract(epoch from $1 - max(made_at))::float8 as "age!" from copy_made group by kind"#,
        now.to_sqlx()
    );
    let copies = copies.fetch_all(&venue.db).await?;
    Ok(Waiting {
        payments: waiting.payments,
        emails: waiting.emails,
        oldest_email: waiting.oldest_email,
        copies: copies
            .into_iter()
            .map(|copy| (copy.kind, copy.age))
            .collect(),
    })
}

/// Every minute: compares the clocks, and keeps the memory of the counters small.
pub async fn compare_clocks(app: &App) -> Result<(), Problem> {
    counters::handle().run_upkeep();
    // The server's own clock on purpose, not `app.clock`: tests set that one.
    let before = jiff::Timestamp::now();
    let theirs = sqlx::query_scalar!(r#"select clock_timestamp() as "at!""#)
        .fetch_one(&app.db)
        .await?
        .to_jiff();
    let after = jiff::Timestamp::now();
    // The answer was given somewhere between the two; only what is outside counts.
    let apart = (before.duration_since(theirs))
        .max(theirs.duration_since(after))
        .max(jiff::SignedDuration::ZERO)
        .as_secs_f64();
    ::metrics::gauge!("clock_difference_seconds").set(apart);
    if apart > CLOCKS_MAY_DIFFER_S {
        tracing::error!(
            seconds = apart,
            "the clocks of the database and of this server differ"
        );
    }
    Ok(())
}
