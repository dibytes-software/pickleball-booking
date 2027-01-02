//! Copies outside Railway (NFR-8 to NFR-10) and the download of everything (FR-62).
//!
//! Every 55 minutes: all tables except payment pictures and invoice files. Every night: the same with the invoice files
//! of months that have no archive yet. After the end of a month, once: its tax archive. All are encrypted with the owner's
//! public key; the key that opens them is never here. How to open one: ops/restore.sh and docs/RUNBOOK.md.

pub mod archive;
pub mod check;
mod pass;
mod redact;
pub mod restored;
pub mod seal;
mod store;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::time::Duration;

use axum::http::Method;
use futures_util::TryStreamExt;
use jiff::civil::DateTime;
use jiff::{SignedDuration, ToSpan};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use tracing::Instrument;

use crate::observe::watcher;
use crate::routes::{Routes, Who};
use crate::worker::LONGEST_ROUND;
use crate::{App, Problem};
use seal::Sealing;
use store::{LogEnd, Store, Table, Tables};

pub const HOURLY: &str = "hourly";
pub const NIGHTLY: &str = "nightly";
pub const TAX_ARCHIVE: &str = "tax_archive";
/// Not a copy: a download of everything that an owner fetches from there.
const DOWNLOAD: &str = "download";

/// At most an hour of work may be missing (NFR-8). The rest of the hour is for the pause between two rounds, and for the
/// time that making a copy takes.
const HOURLY_AFTER: SignedDuration = SignedDuration::from_mins(55);
/// A venue whose newest copy is older than this is missing one. A little more than the time between two copies.
const HOURLY_MISSING: SignedDuration = SignedDuration::from_mins(60);
/// Older than this, and the owner has to hear of it (NFR-24).
const HOURLY_LATE: SignedDuration = SignedDuration::from_mins(90);
/// After the clean-up of 3 AM, so that what was deleted is not in the copy.
const NIGHT_ENDS: i8 = 4;
const KEPT_HOURS: i64 = 48;
/// Its link opens for an hour. Whoever begins in the last minute still needs time to fetch it.
const DOWNLOAD_HOURS: i64 = 4;
const KEPT_NIGHTS: i64 = 14;
const KEPT_YEARS: i16 = 10;

/// Invoice files of months without an archive. No values from outside go into this text.
const FILES: &str = "from document_file f join sales_document d on d.id = f.document_id
    where not exists (select from copy_made c
      where c.kind = 'tax_archive' and c.period = to_char(d.issued_on, 'YYYY-MM'))";

pub fn routes(routes: Routes) -> Routes {
    routes
        .on(
            Who::OwnerWithCode,
            Method::POST,
            "/api/staff/downloads/everything",
            pass::give,
        )
        // Besides, it asks for the pass that the address above gives.
        .on(
            Who::Owner,
            Method::GET,
            "/api/staff/downloads/everything.zip",
            archive::everything,
        )
}

/// One venue after the other. They are all due at the same minute, and each needs several connections for its copy.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Every minute: makes what is due, one after the other.
pub async fn make(app: &App) -> Result<(), Problem> {
    let (app, one) = (app.clone(), ONE.lock().await);
    let work = async move {
        let _one = one;
        round(&app).await
    };
    apart(LONGEST_ROUND, work).await
}

/// Does the work on a thread of its own, because packing and writing large files would hold up everybody else. Whoever
/// waits for it may leave; the work goes on, but not for longer than this. Then it lets go of all it holds: the lock, its
/// files, and pg_dump, which stops.
async fn apart<T: Send + 'static>(
    longest: Duration,
    work: impl Future<Output = Result<T, Problem>> + Send + 'static,
) -> Result<T, Problem> {
    let runtime = tokio::runtime::Handle::current();
    let work = tokio::time::timeout(longest, work).in_current_span();
    let done = tokio::task::spawn_blocking(move || runtime.block_on(work)).await;
    done.map_err(|_| Problem::broken("copies: stopped"))?
        .map_err(|_| Problem::broken("copies: took too long"))?
}

async fn round(app: &App) -> Result<(), Problem> {
    // During an update two copies of the app run side by side. Only one of them does this.
    let mut one = app.db.begin().await?;
    let mine =
        sqlx::query_scalar!(r#"select pg_try_advisory_xact_lock(hashtext('copies')) as "mine!""#)
            .fetch_one(&mut *one)
            .await?;
    let done = if mine { due(app).await } else { Ok(()) };
    // Lets go of the lock now, not some time after this function has returned.
    one.rollback().await?;
    done
}

async fn due(app: &App) -> Result<(), Problem> {
    let now = rules::local(app.clock.now());
    let store = Store::open(app)?;
    if !made_lately(app, HOURLY_AFTER).await? {
        // First, and on its own: these files are not sealed, so they go also while no copy can be made.
        if let Ok(Some(downloads)) = Store::downloads(app) {
            let first_kept = minute(now - DOWNLOAD_HOURS.hours());
            let _in_the_log = downloads.forget(app, DOWNLOAD, &first_kept).await;
        }
        tables(app, &store, HOURLY, &minute(now)).await?;
        store
            .forget(app, HOURLY, &minute(now - KEPT_HOURS.hours()))
            .await?;
        // One signal stands for all venues, so it stays away while one of them has no copy.
        let mut all = true;
        for venue in app.all() {
            all &= made_lately(venue, HOURLY_MISSING).await.unwrap_or(false);
        }
        if all {
            watcher::tell(app, &app.settings.watch_hourly_copy_url, true).await;
        }
    }
    if now.hour() < NIGHT_ENDS {
        return Ok(());
    }
    let today = now.date();
    if !made(app, NIGHTLY, &today.to_string()).await? {
        tables(app, &store, NIGHTLY, &today.to_string()).await?;
        let first_kept = today - (KEPT_NIGHTS - 1).days();
        store.forget(app, NIGHTLY, &first_kept.to_string()).await?;
    }
    if archive::next_month(app, today).await?.is_some() {
        archive::month(app, &store, today).await?;
        let first_kept = format!("{}-01", today.year() - KEPT_YEARS);
        store.forget(app, TAX_ARCHIVE, &first_kept).await?;
    }
    check::nightly(app, today).await
}

/// Names of this kind sort by time.
fn minute(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H%M").to_string()
}

/// Every two minutes, for all venues: is one of them without a copy for too long? The signal above stays away then. But
/// the last one may have come from another venue up to an hour after the last copy of this one, and the watcher would
/// count from there. With one venue there is nothing to add: then the signal is as old as the copy.
pub async fn late(app: &App) -> Result<(), Problem> {
    let several = app.all().iter().filter(|_| app.all().len() > 1);
    let mut late = false;
    for venue in several {
        // A venue that has never had a copy is a new one. The signal waits for its first.
        late |= sqlx::query_scalar!(
            r#"select coalesce(max(made_at) < $1, false) as "late!" from copy_made where kind = 'hourly'"#,
            (venue.clock.now() - HOURLY_LATE).to_sqlx()
        )
        .fetch_one(&venue.db)
        .await?;
    }
    if late {
        watcher::tell(app, &app.settings.watch_hourly_copy_url, false).await;
    }
    Ok(())
}

/// Is there an hourly copy that is young enough? One from the future does not count: then the clock was set back. During
/// an update the clocks of two copies of the app may be a little apart.
async fn made_lately(app: &App, within: SignedDuration) -> Result<bool, Problem> {
    let now = app.clock.now();
    let there = sqlx::query_scalar!(
        r#"select exists (select from copy_made where kind = 'hourly' and made_at > $1 and made_at < $2) as "there!""#,
        (now - within).to_sqlx(),
        (now + SignedDuration::from_mins(1)).to_sqlx()
    );
    Ok(there.fetch_one(&app.db).await?)
}

async fn made(app: &App, kind: &str, period: &str) -> Result<bool, Problem> {
    let there = sqlx::query_scalar!(
        r#"select exists (select from copy_made where kind = $1 and period = $2) as "there!""#,
        kind,
        period
    );
    Ok(there.fetch_one(&app.db).await?)
}

/// The hourly or the nightly copy. Everything in it, and the count next to it, is from the same moment.
async fn tables(app: &App, store: &Store, kind: &str, period: &str) -> Result<(), Problem> {
    let mut tx = app
        .db
        .begin_with("begin isolation level repeatable read")
        .await?;
    let snapshot = sqlx::query_scalar!(r#"select pg_export_snapshot() as "name!""#)
        .fetch_one(&mut *tx)
        .await?;
    let mut counts = summary(&mut tx).await?;
    counts.remove("document_file");
    let log = sqlx::query_as!(
        LogEnd,
        r#"select id, encode(chain, 'hex') as "chain!" from activity_log order by id desc limit 1"#
    )
    .fetch_optional(&mut *tx)
    .await?;
    let empty = ["screenshot", "document_file"];
    let mut dump = Sealing::start(app)?;
    seal::dump(app, &snapshot, &seal::PACKED, &empty, &mut dump).await?;
    let mut files = vec![("tables.dump", dump.finish()?)];
    if kind == NIGHTLY {
        counts.insert("document_file".into(), files_count(&mut tx).await?);
        let mut sealing = Sealing::start(app)?;
        let rows = format!("copy (select f.* {FILES}) to stdout (format binary)");
        copy_out(&mut tx, &rows, &mut sealing).await?;
        files.push(("document_file.copy", sealing.finish()?));
    }
    store.keep(app, (kind, period), (counts, log), files).await
}

async fn summary(db: &mut PgConnection) -> Result<Tables, Problem> {
    let lines = sqlx::query_file!("src/copies/summary.sql")
        .fetch_all(db)
        .await?;
    let table = |rows, digest| Table { rows, digest };
    Ok(lines
        .into_iter()
        .map(|l| (l.name, table(l.rows, l.digest)))
        .collect())
}

/// The same count as in summary.sql, for the files that the nightly copy holds.
async fn files_count(db: &mut PgConnection) -> Result<Table, Problem> {
    let sql = format!("select f.document_id, f.sha256, f.made_at {FILES}");
    count(db, &sql).await
}

/// How many rows a question gives, and a number that changes when anything in them does.
async fn count(db: &mut PgConnection, sql: &str) -> Result<Table, Problem> {
    let sql = format!(
        "select count(*), coalesce(sum(hashtextextended(t::text, 0)), 0)::text from ({sql}) t"
    );
    let (rows, digest) = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_one(db)
        .await?;
    Ok(Table { rows, digest })
}

/// Streams what PostgreSQL gives for a `copy … to stdout` into a file.
async fn copy_out(db: &mut PgConnection, sql: &str, into: &mut impl Write) -> Result<(), Problem> {
    let mut parts = db.copy_out_raw(sql).await?;
    while let Some(part) = parts.try_next().await? {
        into.write_all(&part)?;
    }
    Ok(())
}
