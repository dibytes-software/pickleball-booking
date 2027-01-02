//! ZIP files for people: the tax archive of one month, and the download of everything (FR-62).

use std::fs::File;
use std::io::{self, Seek, Write};
use std::time::Duration;

use axum::Extension;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::TryStreamExt;
use futures_util::stream::try_unfold;
use jiff::ToSpan;
use jiff::civil::Date;
use sqlx::PgConnection;
use tokio::io::AsyncReadExt;
use tokio::sync::{OwnedMutexGuard, watch};
use zip::write::{SimpleFileOptions, StreamWriter};
use zip::{CompressionMethod, ZipWriter};

use super::redact::Redacted;
use super::seal::{self, Sealing};
use super::store::{Growing, Store, Tables};
use super::{KEPT_YEARS, TAX_ARCHIVE, apart, copy_out, count, minute, pass};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::sales::{self, List, no_formula, write_list};
use crate::worker::LONGEST_ROUND;
use crate::{App, Problem};

impl From<zip::result::ZipError> for Problem {
    fn from(e: zip::result::ZipError) -> Self {
        io::Error::from(e).into()
    }
}

type Zip<W> = ZipWriter<StreamWriter<W>>;

/// Without their rows in the download of everything. The first four would let somebody in as staff. The next two only count
/// who tries too often. The papers are in it
/// as files, and twice they would make up half of it. The last three tell of the other venues of this installation: who
/// they are, where the next ones go, and in the counts of each copy how many.
pub const NOT_IN_DOWNLOADS: [&str; 10] = [
    "session",
    "staff_link",
    "backup_code",
    "request",
    "unknown_sign_in",
    "booking_connection",
    "document_file",
    "other_venue",
    "venue_place",
    "copy_made",
];
const PIECE: usize = 64 * 1024;
/// A request ends after 5 minutes without an answer, here and at Railway. By then the file is on its way one way or the
/// other. This counts from the first byte that is packed, because the file is sent while it is being written.
const LENT_WITHIN: Duration = Duration::from_secs(4 * 60);

/// The first closed month without an archive, as its first day. A month waits until all its files are made. One from
/// before the years that are kept needs none: it would be deleted again at once.
pub async fn next_month(app: &App, today: Date) -> Result<Option<Date>, Problem> {
    use jiff_sqlx::ToSqlx;
    let month = sqlx::query_scalar!(
        r#"select m::date from generate_series(
             date_trunc('month', least((select min(issued_on) from sales_document),
               (select min(at) at time zone 'Asia/Manila' from activity_log)::date)::timestamp),
             date_trunc('month', $1::date::timestamp) - interval '1 month', interval '1 month') m
           where m >= make_date($2, 1, 1)
             and not exists (select from copy_made where kind = 'tax_archive' and period = to_char(m, 'YYYY-MM'))
             and not exists (select from sales_document d left join document_file f on f.document_id = d.id
               where date_trunc('month', d.issued_on::timestamp) = m and f.document_id is null)
           order by m limit 1"#,
        today.to_sqlx(),
        i32::from(today.year() - KEPT_YEARS)
    );
    let month = month.fetch_optional(&app.db).await?.flatten();
    Ok(month.map(|m| m.to_jiff()))
}

/// The questions behind the lists of one month: name of the table, and its rows. Of a booking with a paper in this month
/// all payments and refunds are there, so that what was paid agrees with what the papers say. A refund is also there
/// when it has no paper, as after a sale from before the permit.
pub fn lists(month: Date) -> [(&'static str, String); 5] {
    let next = month.saturating_add(1.month());
    let sales = format!("issued_on >= '{month}' and issued_on < '{next}'");
    let of_sales = format!("booking_id in (select booking_id from sales_document where {sales})");
    let midnight = |day: Date| format!("timestamp '{day}' at time zone 'Asia/Manila'");
    let (begins, ends) = (midnight(month), midnight(next));
    let sent_back = format!("made_at >= {begins} and made_at < {ends}");
    [
        (
            "sales_document",
            format!("select * from sales_document where {sales} order by issued_at, id"),
        ),
        (
            "payment",
            format!(
                "select * from payment where {of_sales} or id in (select payment_id from refund where {sent_back})
                 order by sent_at, id"
            ),
        ),
        (
            "refund",
            format!(
                "select * from refund where ({sent_back}) or payment_id in (select id from payment where {of_sales})
                 order by made_at, id"
            ),
        ),
        (
            "activity_log",
            format!(
                "select * from activity_log where at >= {begins} and at < {ends} order by id"
            ),
        ),
        (
            "document_file",
            format!(
                "select document_id, sha256, made_at from document_file where document_id in (select id from sales_document where {sales})"
            ),
        ),
    ]
}

/// Makes the archive of the next month that is due.
pub async fn month(app: &App, store: &Store, today: Date) -> Result<(), Problem> {
    let Some(month) = next_month(app, today).await? else {
        return Ok(());
    };
    let mut tx = app
        .db
        .begin_with("begin isolation level repeatable read")
        .await?;
    let mut zip = ZipWriter::new_stream(Sealing::start(app)?);
    let mut counts = Tables::new();
    for (table, rows) in lists(month) {
        counts.insert(table.into(), count(&mut tx, &rows).await?);
        if table != "document_file" {
            let sql = format!("copy ({rows}) to stdout (format csv, header)");
            let mut list = Vec::new(); // a few megabytes for a month
            copy_out(&mut tx, &sql, &mut list).await?;
            zip.start_file(format!("{table}.csv"), packed())?;
            without_formulas(&list, &mut zip)?;
        }
    }
    let next = month.saturating_add(1.month());
    invoices(app, &mut tx, (month, next), &mut zip).await?;
    let sealed = zip.finish()?.into_inner().finish()?;
    let period = month.strftime("%Y-%m").to_string();
    let files = vec![("archive.zip", sealed)];
    store
        .keep(app, (TAX_ARCHIVE, &period), (counts, None), files)
        .await
}

/// The same list, in which a text that a spreadsheet would run stays text, as in the downloads for the bookkeeper.
fn without_formulas(list: &[u8], into: &mut impl Write) -> Result<(), Problem> {
    let broken = |_: csv::Error| Problem::broken("a list of the tax archive");
    let mut from = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(list);
    let mut to = csv::Writer::from_writer(into);
    for row in from.records() {
        let row = row.map_err(broken)?;
        to.write_record(row.iter().map(no_formula))
            .map_err(broken)?;
    }
    Ok(to.flush()?)
}

fn packed() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

/// Every invoice, credit memo and payment receipt of these days as PDF, one by one from the database. One that has no
/// file yet is drawn here. If that fails there is no ZIP at all, because nobody would see that one is left out.
async fn invoices<W: Write + Send>(
    app: &App,
    db: &mut PgConnection,
    (from, before): (Date, Date),
    zip: &mut Zip<W>,
) -> Result<(), Problem> {
    use jiff_sqlx::ToSqlx;
    let mut files = sqlx::query!(
        r#"select d.id, d.kind, d.number, f.pdf as "pdf?" from sales_document d
           left join document_file f on f.document_id = d.id
           where d.issued_on >= $1 and d.issued_on < $2 order by d.issued_at, d.id"#,
        from.to_sqlx(),
        before.to_sqlx()
    )
    .fetch(db);
    // They are packed already.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    while let Some(file) = files.try_next().await? {
        let kind = file.kind.replace('_', "-");
        let number = match file.number {
            Some(n) => format!("{n:06}"),
            None => file.id.to_string(),
        };
        let pdf = match file.pdf {
            Some(pdf) => pdf,
            None => sales::pdf(app, file.id, false).await?,
        };
        zip.start_file(format!("files/{kind}-{number}.pdf"), stored)?;
        zip.write_all(&pdf)?;
    }
    Ok(())
}

/// GET /api/staff/downloads/everything.zip
///
/// After five years the file has 6.5 GB (load.yml measures it). Railway ends every answer after 15 minutes, and a browser
/// does not go on by itself when that happens. So the file goes to a bucket of its own beside the copies, where nothing
/// ends it, and the answer is a link that works for an hour. Without that bucket, or when it does not take the file in
/// time, the file comes from here.
pub async fn everything(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    pass::check(&app, &me, &headers)?;
    let one = pass::only_one(&app)?;
    // The work goes on when the browser breaks off, and keeps the lock to its end.
    apart(LONGEST_ROUND, made(app, me, one)).await
}

async fn made(app: App, me: Me, one: OwnedMutexGuard<()>) -> Result<Response, Problem> {
    let now = rules::local(app.clock.now());
    let (period, name) = (minute(now), format!("everything-{}.zip", now.date()));
    let file = tempfile::NamedTempFile::new()?;
    let (grown, whole) = watch::channel(false);
    let from = Growing {
        file: file.reopen()?,
        whole,
    };
    // Its name is gone now, so nothing stays on the disk when the program stops.
    let into = Told(file.into_file(), grown);
    let (file, lent) = tokio::join!(
        all_into(&app, &me, into),
        Store::lend(&app, (&period, &name), from, LENT_WITHIN)
    );
    let mut file = file?;
    // What went wrong there is in the log already. The owner gets the file all the same.
    if let Ok(Some(link)) = lent {
        return Ok((StatusCode::SEE_OTHER, [(header::LOCATION, link)]).into_response());
    }
    let bytes = file.stream_position()?;
    file.rewind()?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (header::CONTENT_LENGTH, bytes.to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
    ];
    Ok((headers, Body::from_stream(pieces(file, one))).into_response())
}

/// A file that tells whoever reads it meanwhile that it has grown.
struct Told(File, watch::Sender<bool>);

impl Write for Told {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        let written = self.0.write(piece)?;
        self.1.send_replace(false);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// Packs everything, notes it in the log, and only then says that the file is whole.
async fn all_into(app: &App, me: &Me, into: Told) -> Result<File, Problem> {
    let mut tx = app
        .db
        .begin_with("begin isolation level repeatable read")
        .await?;
    let snapshot = sqlx::query_scalar!(r#"select pg_export_snapshot() as "name!""#)
        .fetch_one(&mut *tx)
        .await?;
    let mut zip = ZipWriter::new_stream(into);
    zip.start_file("READ-ME.txt", packed())?;
    zip.write_all(include_bytes!("read-me.txt"))?;
    // Pictures are written as digits, twice their size. Level 2 is the quickest that makes up for it: level 1 does not
    // fit its codes to what comes.
    zip.start_file(
        "database.sql",
        packed().compression_level(Some(2)).large_file(true),
    )?;
    let mut text = Redacted::new(&mut zip);
    seal::dump(app, &snapshot, &seal::AS_TEXT, &NOT_IN_DOWNLOADS, &mut text).await?;
    text.finish()?;
    let always = (Date::constant(1, 1, 1), Date::MAX);
    invoices(app, &mut tx, always, &mut zip).await?;
    let (from, to) = all_days(&mut tx, rules::day_of(app.clock.now())).await?;
    tx.rollback().await?;
    // The same files as the downloads for the bookkeeper. They are read a moment later than the copy above.
    for list in List::ALL {
        zip.start_file(format!("spreadsheets/{}.csv", list.name()), packed())?;
        write_list(app, list, from, to, &mut zip).await?;
    }
    let Told(file, grown) = zip.finish()?.into_inner();
    noted(app, me).await?;
    grown.send_replace(true);
    Ok(file)
}

/// From the first to the last day that any list has a row for.
async fn all_days(db: &mut PgConnection, today: Date) -> Result<(Date, Date), Problem> {
    let days = sqlx::query!(
        r#"select min(day) as "first?", max(day) as "last?" from (
             select play_day as day from booking
             union all select issued_on from sales_document
             union all select arrived_on from payment
             union all select refunded_on from refund
             union all select (at at time zone 'Asia/Manila')::date from activity_log) d"#
    )
    .fetch_one(db)
    .await?;
    let or_today = |day: Option<jiff_sqlx::Date>| day.map_or(today, |day| day.to_jiff());
    Ok((or_today(days.first), or_today(days.last)))
}

async fn noted(app: &App, me: &Me) -> Result<(), Problem> {
    let mut tx = app.db.begin().await?;
    let entry = Entry {
        by: By::Staff(me),
        action: "everything.downloaded",
        booking: None,
        old: None,
        new: None,
        reason: None,
    };
    activity::write(&mut tx, app.clock.now(), entry).await?;
    Ok(tx.commit().await?)
}

/// `one` is let go with the last byte, or when the browser breaks off.
fn pieces(
    file: File,
    one: OwnedMutexGuard<()>,
) -> impl futures_util::Stream<Item = io::Result<Bytes>> {
    let file = (tokio::fs::File::from_std(file), one);
    try_unfold(file, |(mut file, one)| async move {
        let mut piece = Vec::with_capacity(PIECE);
        let read = (&mut file)
            .take(PIECE as u64)
            .read_to_end(&mut piece)
            .await?;
        Ok((read > 0).then(|| (Bytes::from(piece), (file, one))))
    })
}
