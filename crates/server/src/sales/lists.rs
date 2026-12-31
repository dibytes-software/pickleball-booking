//! Spreadsheet files for the bookkeeper, for any period, and the sales list on paper.
//!
//! A file is read and sent a few days at a time, so it never stands in memory as a whole, and no connection to the
//! database waits for a slow reader.

use std::io::{self, Write};

use axum::body::Body;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use futures_util::stream::{once, try_unfold};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use rules::{Money, RejectReason, words};
use serde::Deserialize;
use sqlx::PgConnection;

use super::files::pdf_answer;
use super::issue::{card, method, seller, six_digits};
use crate::error::Asked;
use crate::{App, Problem, activity, bookings};

/// Bytes that are collected before they are sent, or more if one day has more.
const ENOUGH: usize = 32 * 1024;

/// So that Excel reads ñ and ₱.
const UTF8: &[u8] = "\u{feff}".as_bytes();

type Row = Vec<String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Sales,
    Discounts,
    Bookings,
    Payments,
    Log,
}

impl List {
    pub const ALL: [Self; 5] = [
        Self::Sales,
        Self::Discounts,
        Self::Bookings,
        Self::Payments,
        Self::Log,
    ];

    /// Address and name of the file, without `.csv`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sales => "sales",
            Self::Discounts => "discounts",
            Self::Bookings => "bookings",
            Self::Payments => "payments",
            Self::Log => "log",
        }
    }

    fn columns(self) -> &'static [&'static str] {
        match self {
            // R-43 asks for date, TIN, name, address, description, invoice number, amount, discount, VAT, net sales.
            Self::Sales => &[
                "Date",
                "Document",
                "Number",
                "Corrects invoice",
                "Paper invoice number",
                "Paper invoice date",
                "Customer",
                "TIN",
                "Address",
                "Description",
                "Price before VAT",
                "Discount",
                "Net sales",
                "Sales with VAT",
                "Sales free of VAT",
                "VAT",
                "Total",
                "Booking code",
            ],
            // R-29 asks for name, ID number, gross, discount, date, invoice number.
            Self::Discounts => &[
                "Date",
                "Name",
                "Legal discount",
                "ID number",
                "Price with VAT",
                "Price before VAT",
                "Discount",
                "VAT",
                "Total",
                "Document",
                "Number",
                "Corrects invoice",
                "Booking code",
            ],
            Self::Bookings => &[
                "Day of play",
                "Hours",
                "Court",
                "Booking code",
                "Name",
                "State",
                "Booked through",
                "Made at",
                "Made by",
                "Legal discount",
                "Price with VAT",
                "Discount",
                "Total",
                "Checked in at",
                "Did not come",
            ],
            Self::Payments => &[
                "Date",
                "What",
                "Method",
                "Reference number",
                "Amount due",
                "Amount",
                "Decision",
                "By",
                "Decided at",
                "Reason",
                "Name",
                "Booking code",
            ],
            Self::Log => &[
                "Entry",
                "At",
                "Who",
                "What happened",
                "Reason",
                "Booking code",
            ],
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Period {
    from: Date,
    to: Date,
}

fn wrong_end(fix: &str) -> Problem {
    Problem::fields([("to", fix.to_owned())].into())
}

impl Period {
    fn checked(self) -> Result<(Date, Date), Problem> {
        let Self { from, to } = self;
        if to < from {
            return Err(wrong_end("The last day comes before the first one"));
        }
        if to > from.saturating_add(11.years()) {
            return Err(wrong_end("Choose 11 years or less at a time"));
        }
        Ok((from, to))
    }
}

/// GET /api/staff/downloads/{list}.csv?from=&to=
pub(super) async fn download(
    list: List,
    State(app): State<App>,
    Asked(period): Asked<Period>,
) -> Result<Response, Problem> {
    let (from, to) = period.checked()?;
    let days = try_unfold(Some(from), move |day| {
        let app = app.clone();
        async move {
            let Some(day) = day else { return Ok(None) };
            part(&app, list, day, to).await.map(Some)
        }
    });
    let start = head(list)?;
    // An error in the middle breaks the download off, so that nobody takes half a list for a whole one.
    let file = once(async { Ok(start) })
        .chain(days)
        .map(|part| part.map_err(|p: Problem| io::Error::other(p.code)));
    let name = format!(
        "attachment; filename=\"{}-{from}-to-{to}.csv\"",
        list.name()
    );
    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, name),
    ];
    Ok((headers, Body::from_stream(file)).into_response())
}

/// Rows on one print. Five courts sold hour by hour, fifteen hours a day, make 2325 in the longest month.
// ponytail: laid out in one go and in memory. For more, cut the print into parts of a month each.
const MOST_PRINTED: usize = 4000;

/// How much of the page's width each column of the sales list gets.
const WIDTHS: [u32; 18] = [
    33, 28, 24, 24, 27, 33, 38, 36, 40, 57, 32, 26, 32, 32, 26, 28, 32, 27,
];

/// "Price before VAT" to "Total".
const AMOUNTS: std::ops::Range<usize> = 10..17;

/// GET /api/staff/downloads/sales.pdf?from=&to= The rows of sales.csv and what they add up to, on A4 (FR-42).
pub(super) async fn print_sales(
    State(app): State<App>,
    Asked(period): Asked<Period>,
) -> Result<Response, Problem> {
    let (from, to) = period.checked()?;
    let mut db = app.db.acquire().await?;
    let no_venue = "Save the details of the venue under Settings first.";
    let seller = seller(&mut db).await?;
    let seller = seller.ok_or_else(|| Problem::conflict("no_venue", no_venue))?;
    let (mut rows, mut day) = (Vec::new(), Some(from));
    while let Some(today) = day {
        rows.extend(sales(&mut db, List::Sales, today).await?);
        if rows.len() > MOST_PRINTED {
            return Err(wrong_end(
                "This is too much for one print. Choose fewer days",
            ));
        }
        day = today.tomorrow().ok().filter(|next| *next <= to);
    }
    drop(db);
    let columns = List::Sales.columns().iter().map(ToString::to_string);
    let list = papers::List {
        seller,
        title: format!(
            "Sales list, {} to {}",
            words::long_date(from),
            words::long_date(to)
        ),
        made_at: app.clock.now(),
        totals: (0..WIDTHS.len())
            .map(|column| total(&rows, column))
            .collect::<Result<_, _>>()?,
        columns: columns.zip(WIDTHS).collect(),
        rows,
    };
    // Laying out pages takes the processor for a while, so it stays away from the threads that answer requests.
    match tokio::task::spawn_blocking(move || papers::list_pdf(&list)).await {
        Ok(Ok(pdf)) => Ok(pdf_answer(&format!("sales-{from}-to-{to}.pdf"), pdf)),
        _ => Err(Problem::broken("the sales list on paper")),
    }
}

/// Nothing for a column that holds no amounts.
fn total(rows: &[Row], column: usize) -> Result<String, Problem> {
    if !AMOUNTS.contains(&column) {
        return Ok(String::new());
    }
    let amounts = rows.iter().map(|row| row[column].parse::<Money>());
    let sum: Result<Money, _> = amounts.sum();
    sum.map(money)
        .map_err(|_| Problem::broken("an amount of the sales list"))
}

/// Writes one whole list, for example into the zip with everything.
pub async fn write_list(
    app: &App,
    list: List,
    from: Date,
    to: Date,
    out: &mut (impl Write + Send),
) -> Result<(), Problem> {
    let mut write = |bytes: Vec<u8>| {
        out.write_all(&bytes)
            .map_err(|_| Problem::broken("writing a list"))
    };
    write(head(list)?)?;
    let mut day = Some(from).filter(|day| *day <= to);
    while let Some(from) = day {
        let (rows, next) = part(app, list, from, to).await?;
        write(rows)?;
        day = next;
    }
    Ok(())
}

fn head(list: List) -> Result<Vec<u8>, Problem> {
    let columns: Row = list.columns().iter().map(ToString::to_string).collect();
    Ok([UTF8, &csv_of(&[columns])?].concat())
}

/// The rows of some days, and the day that comes next.
async fn part(
    app: &App,
    list: List,
    from: Date,
    to: Date,
) -> Result<(Vec<u8>, Option<Date>), Problem> {
    let mut db = app.db.acquire().await?;
    let (mut part, mut day) = (Vec::new(), Some(from));
    while let Some(today) = day.filter(|_| part.len() < ENOUGH) {
        let rows = match list {
            List::Sales | List::Discounts => sales(&mut db, list, today).await?,
            List::Bookings => bookings_of(&mut db, today).await?,
            List::Payments => payments(&mut db, today).await?,
            List::Log => log(&mut db, today).await?,
        };
        part.extend(csv_of(&rows)?);
        day = today.tomorrow().ok().filter(|next| *next <= to);
    }
    Ok((part, day))
}

fn csv_of(rows: &[Row]) -> Result<Vec<u8>, Problem> {
    let broken = || Problem::broken("a row of a list");
    let mut csv = csv::Writer::from_writer(Vec::new());
    for row in rows {
        csv.write_record(row).map_err(|_| broken())?;
    }
    csv.into_inner().map_err(|_| broken())
}

/// Text from people. One that a spreadsheet would run as a formula gets an apostrophe in front and stays text (FR-50).
pub fn text(typed: &str) -> String {
    if typed.starts_with(|c: char| c.is_control() || "=+-@".contains(c)) {
        format!("'{typed}")
    } else {
        typed.to_owned()
    }
}

/// Nothing is an empty cell.
fn cell<T>(value: Option<T>, write: impl Fn(T) -> String) -> String {
    value.map(write).unwrap_or_default()
}

fn some_text(typed: Option<&str>) -> String {
    cell(typed, text)
}

/// Pesos without the ₱, so that a spreadsheet can add them up. A zero comes from the database without places.
fn money(amount: Money) -> String {
    rules::two_places(amount).to_string()
}

fn moment(at: Option<jiff_sqlx::Timestamp>) -> String {
    cell(at, |at| words::day_and_time(at.to_jiff()))
}

/// A word of the database as people read it: "to_check" is "To check".
fn plain(word: &str) -> String {
    let mut signs = word.chars();
    let first = signs.next().map(|sign| sign.to_ascii_uppercase());
    let rest = signs.map(|sign| if sign == '_' { ' ' } else { sign });
    first.into_iter().chain(rest).collect()
}

struct Sale {
    kind: String,
    number: Option<i32>,
    corrects: Option<i32>,
    paper_number: Option<String>,
    paper_date: Option<jiff_sqlx::Date>,
    buyer_name: String,
    buyer_tin: Option<String>,
    buyer_address: Option<String>,
    description: Option<String>,
    discount_kind: Option<String>,
    discount_id_number: Option<String>,
    listed: Money,
    before_vat: Money,
    discount: Money,
    vatable_sales: Money,
    vat_exempt_sales: Money,
    vat: Money,
    total: Money,
    code: String,
}

/// Invoices and credit memos of a day. A sale from before the permit has its invoice on paper, so it stands here with
/// its paper number, once that is typed; its amounts come from the newest payment receipt.
async fn sales(db: &mut PgConnection, list: List, day: Date) -> Result<Vec<Row>, Problem> {
    let rows = sqlx::query_as!(
        Sale,
        r#"select d.kind, d.number, c.number as "corrects?",
             case d.kind when 'payment_receipt' then b.paper_number else d.paper_number end as "paper_number?",
             case d.kind when 'payment_receipt' then b.paper_date else d.paper_date end as "paper_date?",
             d.buyer_name, d.buyer_tin, d.buyer_address,
             (select string_agg(l.value ->> 'text', '; ') from jsonb_array_elements(d.content -> 'lines') l)
               as "description?",
             d.discount_kind, d.discount_id_number, d.listed, d.before_vat, d.discount, d.vatable_sales,
             d.vat_exempt_sales, d.vat, d.total, b.code
           from sales_document d join booking b on b.id = d.booking_id left join sales_document c on c.id = d.corrects
           where d.issued_on = $1 and (d.discount_kind is not null or $2)
             and (d.kind <> 'payment_receipt' or (b.paper_needed
               and exists (select from payment p where p.booking_id = b.id and p.purpose = 'booking'
                             and p.decision = 'approved')
               and not exists (select from sales_document n where n.booking_id = b.id and n.kind = 'payment_receipt'
                                 and (n.issued_at, n.id) > (d.issued_at, d.id))))
           order by d.issued_at, d.id"#,
        day.to_sqlx(),
        list == List::Sales
    )
    .fetch_all(db)
    .await?;
    let row = |sale: &Sale| match list {
        List::Discounts => sale.discount_row(day),
        _ => sale.sales_row(day),
    };
    Ok(rows.iter().map(row).collect())
}

impl Sale {
    fn document(&self) -> [String; 3] {
        let document = match self.kind.as_str() {
            "invoice" => "Invoice",
            "credit_memo" => "Credit memo",
            _ => "Paper invoice",
        };
        let number = match self.number {
            Some(number) => six_digits(number),
            None => some_text(self.paper_number.as_deref()),
        };
        [document.to_owned(), number, cell(self.corrects, six_digits)]
    }

    /// What a credit memo takes back counts below zero.
    fn signed(&self, amount: Money) -> String {
        if self.kind == "credit_memo" {
            money(Money::ZERO - amount)
        } else {
            money(amount)
        }
    }

    fn sales_row(&self, day: Date) -> Row {
        let [document, number, corrects] = self.document();
        vec![
            day.to_string(),
            document,
            number,
            corrects,
            some_text(self.paper_number.as_deref()),
            cell(self.paper_date, |day| day.to_jiff().to_string()),
            text(&self.buyer_name),
            some_text(self.buyer_tin.as_deref()),
            some_text(self.buyer_address.as_deref()),
            some_text(self.description.as_deref()),
            self.signed(self.before_vat),
            self.signed(self.discount),
            self.signed(self.vatable_sales + self.vat_exempt_sales),
            self.signed(self.vatable_sales),
            self.signed(self.vat_exempt_sales),
            self.signed(self.vat),
            self.signed(self.total),
            self.code.clone(),
        ]
    }

    fn discount_row(&self, day: Date) -> Row {
        let [document, number, corrects] = self.document();
        vec![
            day.to_string(),
            text(&self.buyer_name),
            cell(self.discount_kind.as_deref(), |kind| card(kind).to_owned()),
            some_text(self.discount_id_number.as_deref()),
            self.signed(self.listed),
            self.signed(self.before_vat),
            self.signed(self.discount),
            self.signed(self.vat),
            self.signed(self.total),
            document,
            number,
            corrects,
            self.code.clone(),
        ]
    }
}

/// Bookings by the day of play, with those that lost their court or their money. Holds are not bookings yet. Email
/// addresses and mobile numbers stay out, because the bookkeeper has no use for them.
async fn bookings_of(db: &mut PgConnection, day: Date) -> Result<Vec<Row>, Problem> {
    let more = sqlx::query!(
        r#"select b.id, b.channel, b.made_at, s.name as "made_by?", b.discount_kind, b.listed, b.discount
           from booking b left join staff s on s.id = b.made_by
           where b.play_day = $1 and b.state not in ('held', 'ran_out') order by b.starts_at, b.id"#,
        day.to_sqlx()
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<_> = more.iter().map(|b| b.id).collect();
    let lines = bookings::lines(db, &ids).await?;
    let time = |at: Option<Timestamp>| cell(at, words::day_and_time);
    let row = lines.into_iter().zip(more).map(|(line, b)| {
        vec![
            day.to_string(),
            words::hours(&line.slot.hours),
            text(&line.slot.court),
            line.code,
            text(&line.name),
            plain(&line.state),
            plain(&b.channel),
            moment(Some(b.made_at)),
            some_text(b.made_by.as_deref()),
            cell(b.discount_kind.as_deref(), |kind| card(kind).to_owned()),
            money(b.listed),
            money(b.discount),
            money(line.total),
            time(line.checked_in_at),
            time(line.missed_at),
        ]
    });
    Ok(row.collect())
}

/// Money by the day it moved, as in the closing totals: the column "Amount" adds up to their net.
async fn payments(db: &mut PgConnection, day: Date) -> Result<Vec<Row>, Problem> {
    let came_in = sqlx::query!(
        r#"select p.purpose, p.method, p.reference_number, p.amount_due, p.amount_arrived, p.decision,
             s.name as "by?", p.decided_at, p.reject_reason, p.note, p.reuse_reason, b.name, b.code
           from payment p join booking b on b.id = p.booking_id left join staff s on s.id = p.decided_by
           where p.arrived_on = $1 order by p.sent_at, p.id"#,
        day.to_sqlx()
    )
    .fetch_all(&mut *db)
    .await?;
    let went_out = sqlx::query!(
        r#"select r.method, r.reference_number, r.amount, r.reason, r.made_at, s.name as by, b.name, b.code
           from refund r join payment p on p.id = r.payment_id join booking b on b.id = p.booking_id
             join staff s on s.id = r.made_by
           where r.refunded_on = $1 order by r.made_at, r.id"#,
        day.to_sqlx()
    )
    .fetch_all(db)
    .await?;
    let came_in = came_in.into_iter().map(|p| {
        let rejected = p.reject_reason.and_then(|word| word.parse().ok());
        let rejected = rejected.map(|r: RejectReason| r.sentence(p.note.as_deref()).to_owned());
        let what = match p.purpose.as_str() {
            "difference" => "Difference",
            _ => "Payment",
        };
        vec![
            day.to_string(),
            what.to_owned(),
            method(&p.method).to_owned(),
            some_text(p.reference_number.as_deref()),
            money(p.amount_due),
            cell(p.amount_arrived, money),
            cell(p.decision.as_deref(), plain),
            some_text(p.by.as_deref()),
            moment(p.decided_at),
            some_text(rejected.or(p.reuse_reason).as_deref()),
            text(&p.name),
            p.code,
        ]
    });
    let went_out = went_out.into_iter().map(|r| {
        vec![
            day.to_string(),
            "Refund".to_owned(),
            method(&r.method).to_owned(),
            some_text(r.reference_number.as_deref()),
            String::new(),
            money(Money::ZERO - r.amount),
            String::new(),
            text(&r.by),
            moment(Some(r.made_at)),
            text(&r.reason),
            text(&r.name),
            r.code,
        ]
    });
    Ok(came_in.chain(went_out).collect())
}

/// The activity log in plain words, with old and new values.
async fn log(db: &mut PgConnection, day: Date) -> Result<Vec<Row>, Problem> {
    let rows = sqlx::query!(
        r#"select l.id, l.at, l.who, l.action, l.old_value, l.new_value, l.reason, b.code as "code?"
           from activity_log l left join booking b on b.id = l.booking_id
           where l.at >= $1 and l.at < $2 order by l.id"#,
        rules::at_hour(day, 0).to_sqlx(),
        rules::at_hour(day, 24).to_sqlx()
    )
    .fetch_all(db)
    .await?;
    let row = rows.into_iter().map(|l| {
        let what = activity::sentence(&l.action, l.old_value.as_ref(), l.new_value.as_ref());
        vec![
            l.id.to_string(),
            moment(Some(l.at)),
            text(&l.who),
            text(&what),
            some_text(l.reason.as_deref()),
            l.code.unwrap_or_default(),
        ]
    });
    Ok(row.collect())
}

#[cfg(test)]
mod tests;
