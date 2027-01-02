//! Compares everything the app makes from the database with the database (NFR-9): the three copies outside, emails,
//! invoice files. By hand: `pickleball-booking check <what>`. Every night by itself, together with the chain of the log.

use std::collections::BTreeMap;
use std::path::Path;

use jiff::civil::Date;
use jiff::{SignedDuration, ToSpan};
use jiff_sqlx::ToSqlx;
use serde_json::json;

use super::archive::{lists, next_month};
use super::seal::hex;
use super::store::{Store, Tables};
use super::{HOURLY, NIGHTLY, TAX_ARCHIVE, count};
use crate::observe::watcher;
use crate::people::access;
use crate::{App, Problem};

#[derive(Debug, Clone, Copy, PartialEq, clap::ValueEnum)]
pub enum What {
    HourlyCopy,
    NightlyCopy,
    TaxArchive,
    Emails,
    DocumentFiles,
}

pub const ALL: [What; 5] = [
    What::HourlyCopy,
    What::NightlyCopy,
    What::TaxArchive,
    What::Emails,
    What::DocumentFiles,
];

type Sheet = BTreeMap<String, String>;

/// What the database says, and what the copy says, under the same names.
#[derive(Debug, Default)]
pub struct Compared {
    pub here: Sheet,
    pub there: Sheet,
    /// Too old, or a copy is missing altogether.
    pub late: bool,
}

impl Compared {
    /// Names that are missing, extra or different.
    pub fn wrong(&self) -> Vec<&str> {
        let differs = |name: &&String| self.here.get(*name) != self.there.get(*name);
        let mut names: Vec<_> = self
            .here
            .keys()
            .chain(self.there.keys())
            .filter(differs)
            .collect();
        names.sort();
        names.dedup();
        names.into_iter().map(String::as_str).collect()
    }

    pub fn is_right(&self) -> bool {
        !self.late && self.wrong().is_empty()
    }

    /// Two tables with the columns `name` and `value`, for a program that compares them.
    pub fn write_to(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        for (file, sheet) in [("source.tsv", &self.here), ("copy.tsv", &self.there)] {
            let lines: String = sheet.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
            std::fs::write(folder.join(file), format!("name\tvalue\n{lines}"))?;
        }
        Ok(())
    }
}

pub async fn compare(app: &App, what: What) -> Result<Compared, Problem> {
    match what {
        What::HourlyCopy => copy(app, HOURLY, SignedDuration::from_mins(90)).await,
        What::NightlyCopy => copy(app, NIGHTLY, SignedDuration::from_hours(26)).await,
        What::TaxArchive => tax_archive(app).await,
        What::Emails => emails(app).await,
        What::DocumentFiles => document_files(app).await,
    }
}

/// The newest copy of a kind: is it there, complete and undamaged, and young enough?
/// What is inside can only be read with the owner's key; ops/restore.sh compares that.
async fn copy(app: &App, kind: &str, oldest: SignedDuration) -> Result<Compared, Problem> {
    let newest = sqlx::query!(
        "select period, sha256, row_counts, made_at from copy_made where kind = $1 order by period desc limit 1",
        kind
    );
    let Some(noted) = newest.fetch_optional(&app.db).await? else {
        return Ok(Compared {
            late: true,
            ..Default::default()
        });
    };
    let store = Store::open(app)?;
    let (about, sha256) = store.about(kind, &noted.period).await?;
    let tables: Tables = serde_json::from_value(noted.row_counts)
        .map_err(|_| Problem::broken("check: row counts cannot be read"))?;
    let mut here = sheet(&tables);
    let mut there = sheet(&about.tables);
    here.insert("about.json".into(), hex(&noted.sha256));
    there.insert("about.json".into(), hex(&sha256));
    for file in about.files {
        if let Some(sum) = store.sha256(kind, &noted.period, &file.name).await? {
            there.insert(file.name.clone(), sum);
        }
        here.insert(file.name, file.sha256);
    }
    Ok(Compared {
        here,
        there,
        late: app.clock.now().duration_since(noted.made_at.to_jiff()) > oldest,
    })
}

fn sheet(tables: &Tables) -> Sheet {
    let line = |t: &super::Table| format!("{} rows, {}", t.rows, t.digest);
    tables.iter().map(|(n, t)| (n.clone(), line(t))).collect()
}

/// The newest archive, and besides: its invoices, files and log entries never change, so they still agree with the database.
async fn tax_archive(app: &App) -> Result<Compared, Problem> {
    let overdue = next_month(app, rules::day_of(app.clock.now()) - 2.days()).await?;
    let newest =
        sqlx::query_scalar!(r#"select max(period) from copy_made where kind = 'tax_archive'"#);
    let Some(period) = newest.fetch_one(&app.db).await? else {
        return Ok(Compared {
            late: overdue.is_some(),
            ..Default::default()
        });
    };
    let mut compared = copy(app, TAX_ARCHIVE, SignedDuration::MAX).await?;
    compared.late = overdue.is_some();
    let month: Date = format!("{period}-01")
        .parse()
        .map_err(|_| Problem::broken("check: the name of a month"))?;
    let mut db = app.db.acquire().await?;
    let mut now = Tables::new();
    for (table, rows) in lists(month) {
        if ["sales_document", "document_file", "activity_log"].contains(&table) {
            now.insert(table.into(), count(&mut db, &rows).await?);
        }
    }
    compared.here.extend(sheet(&now));
    Ok(compared)
}

/// Every paid booking of the last 30 days has its email with the QR code, and no email is overdue by a minute.
async fn emails(app: &App) -> Result<Compared, Problem> {
    let now = app.clock.now();
    let paid = sqlx::query!(
        r#"select b.id, exists (select from email e where e.booking_id = b.id and e.kind = 'yours') as "written!"
           from booking b
           where b.state = 'confirmed' and b.email is not null and exists (select from payment p
             where p.booking_id = b.id and p.decision = 'approved' and p.decided_at between $1 and $2)"#,
        (now - SignedDuration::from_hours(30 * 24)).to_sqlx(),
        (now - SignedDuration::from_mins(1)).to_sqlx()
    )
    .fetch_all(&app.db)
    .await?;
    let overdue = sqlx::query_scalar!(
        r#"select count(*) as "n!" from email where state = 'waiting' and next_try_at < $1"#,
        (now - SignedDuration::from_mins(1)).to_sqlx()
    )
    .fetch_one(&app.db)
    .await?;
    let line = |id: &uuid::Uuid| (id.to_string(), "written".to_owned());
    Ok(Compared {
        here: paid.iter().map(|b| line(&b.id)).collect(),
        there: paid
            .iter()
            .filter(|b| b.written)
            .map(|b| line(&b.id))
            .collect(),
        late: overdue > 0,
    })
}

/// Every invoice, credit memo and payment receipt older than a minute has its PDF, and none is damaged.
async fn document_files(app: &App) -> Result<Compared, Problem> {
    let files = sqlx::query!(
        r#"select d.id as "id!", f.sha256 as "noted?", sha256(f.pdf) as "found?"
           from sales_document d left join document_file f on f.document_id = d.id where d.issued_at < $1"#,
        (app.clock.now() - SignedDuration::from_mins(1)).to_sqlx()
    )
    .fetch_all(&app.db)
    .await?;
    let sum = |s: &Option<Vec<u8>>| s.as_deref().map(hex);
    let here = |f: &Option<Vec<u8>>| sum(f).unwrap_or_else(|| "a file".into());
    Ok(Compared {
        here: files
            .iter()
            .map(|f| (f.id.to_string(), here(&f.noted)))
            .collect(),
        there: files
            .iter()
            .filter_map(|f| Some((f.id.to_string(), sum(&f.found)?)))
            .collect(),
        late: false,
    })
}

/// Entries of the log that do not fit the one before, and copies with another log that no restore explains.
/// The first finds a changed entry, the second a log that was cut short or calculated anew.
async fn log(app: &App) -> Result<i64, Problem> {
    let store = Store::open(app)?;
    let explained = store.taken_away().await?;
    let others = other_logs(app, &store).await?;
    let others = others.iter().filter(|(_, end)| !explained.contains(end));
    let broken = sqlx::query_scalar!(r#"select count(*) as "n!" from activity_log_broken"#);
    Ok(broken.fetch_one(&app.db).await? + others.count() as i64)
}

/// Copies whose last entry is no longer in the log as it was, the oldest first: the name of the copy, and the chain of
/// that entry.
pub async fn other_logs(app: &App, store: &Store) -> Result<Vec<(String, String)>, Problem> {
    let mut others = Vec::new();
    for (copy, end) in store.log_ends().await? {
        let there = sqlx::query_scalar!(
            r#"select exists (select from activity_log where id = $1 and encode(chain, 'hex') = $2) as "there!""#,
            end.id,
            end.chain
        );
        if !there.fetch_one(&app.db).await? {
            others.push((copy, end.chain));
        }
    }
    others.sort_by_key(|(copy, _)| copy.split_once('/').map(|(_, period)| period.to_owned()));
    Ok(others)
}

/// Once a night, after the copies: everything above and the chain of the log. The watcher hears the result; when it
/// hears nothing, it tells the owner too.
pub async fn nightly(app: &App, today: Date) -> Result<(), Problem> {
    let period = today.to_string();
    let started = app.clock.now();
    let done = sqlx::query_scalar!(
        r#"select exists (select from job_run where name = 'nightly_check' and period = $1 and done_at is not null) as "done!""#,
        period
    );
    if done.fetch_one(&app.db).await? {
        return Ok(());
    }
    let mut result = serde_json::Map::new();
    let log = log(app).await?;
    result.insert("activity_log".into(), json!({ "wrong": log }));
    // Secrets that do not open stop the start of the first venue. At another one only this tells of them.
    let opens = access::check_settings(app).await.is_ok();
    result.insert("secrets".into(), json!({ "wrong": u8::from(!opens) }));
    let mut right = log == 0 && opens;
    for what in ALL {
        let compared = compare(app, what).await?;
        right &= compared.is_right();
        let line = json!({ "wrong": compared.wrong().len(), "late": compared.late });
        result.insert(name(what), line);
    }
    result.insert("right".into(), json!(right));
    let result = serde_json::Value::Object(result);
    if !right {
        // Only counts: no name, no number.
        tracing::error!(%result, "the nightly check found a difference");
    }
    sqlx::query!(
        "insert into job_run (name, period, started_at, done_at, result) values ('nightly_check', $1, $2, $3, $4)
         on conflict (name, period) do update set done_at = $3, result = $4",
        period,
        started.to_sqlx(),
        app.clock.now().to_sqlx(),
        result
    )
    .execute(&app.db)
    .await?;
    // One signal stands for all venues. Trouble is told at once, "all right" by the venue that is looked at last.
    let mut all = right;
    if right {
        for venue in app.all() {
            all &= was_right(venue, &period).await.unwrap_or(false);
        }
    }
    if all || !right {
        watcher::tell(app, &app.settings.watch_nightly_check_url, right).await;
    }
    Ok(())
}

async fn was_right(app: &App, period: &str) -> Result<bool, Problem> {
    let right = sqlx::query_scalar!(
        r#"select exists (select from job_run where name = 'nightly_check' and period = $1 and result->'right' = 'true') as "right!""#,
        period
    );
    Ok(right.fetch_one(&app.db).await?)
}

pub fn name(what: What) -> String {
    use clap::ValueEnum;
    what.to_possible_value()
        .map(|v| v.get_name().to_owned())
        .unwrap_or_default()
}
