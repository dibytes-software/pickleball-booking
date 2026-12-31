//! Everything about one booking on one page. The number of questions to the database is the same for every booking.

use jiff::Timestamp;
use jiff::civil::Date;
use rules::{Amounts, Money};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use super::moves::Paid;
use crate::Problem;
use crate::activity::{self, LogLine};
use crate::auth::Me;
use crate::bookings::{self, BookingLine, Company, Decision, Discount, DocumentLine};

/// `BookingRecord` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct BookingRecord {
    pub now: Timestamp,
    pub booking: BookingLine,
    pub channel: String,
    pub made_at: Timestamp,
    pub made_by: Option<String>,
    pub email: Option<String>,
    pub mobile: Option<String>,
    pub company: Option<Company>,
    pub discount: Option<Discount>,
    pub amounts: Amounts,
    pub payments: Vec<PaymentOfBooking>,
    pub documents: Vec<DocumentLine>,
    pub paper_needed: bool,
    pub paper_number: Option<String>,
    pub paper_date: Option<Date>,
    pub to_settle: Vec<SettleLine>,
    pub emails: Vec<EmailLine>,
    pub history: Vec<LogLine>,
    pub may: Vec<&'static str>,
    /// How many hours a new time needs. More than `booking.slot` shows while a block's money is not settled.
    pub hours_to_move: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct PaymentOfBooking {
    pub id: Uuid,
    pub purpose: String,
    pub method: String,
    pub reference_number: Option<String>,
    pub amount_due: Money,
    pub amount_arrived: Option<Money>,
    pub refunded_total: Money,
    pub sent_at: Timestamp,
    pub decision: Option<Decision>,
}

/// `SettleLine` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct SettleLine {
    pub id: Uuid,
    pub booking: BookingLine,
    pub why: String,
    pub amount: Money,
    pub method: String,
    pub purpose: String,
    pub created_at: Timestamp,
    pub mobile: Option<String>,
    pub email: Option<String>,
    pub closed: Option<Closed>,
}

#[derive(Debug, Serialize)]
pub struct Closed {
    pub how: String,
    pub by: String,
    pub at: Timestamp,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EmailLine {
    pub id: Uuid,
    pub kind: String,
    pub to: Option<String>,
    pub state: String,
    pub created_at: Timestamp,
    pub sent_at: Option<Timestamp>,
}

pub async fn record(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
) -> Result<BookingRecord, Problem> {
    let line = bookings::lines(db, &[booking]).await?.pop();
    let line = line.ok_or_else(Problem::not_found)?;
    let b = sqlx::query!(
        r#"select b.channel, b.made_at, m.name as "made_by?", b.email, b.mobile, b.company_name, b.company_address,
             b.company_tin, b.discount_kind, b.discount_id_number, b.listed, b.paper_needed, b.paper_number, b.paper_date
           from booking b left join staff m on m.id = b.made_by where b.id = $1"#,
        booking
    )
    .fetch_one(&mut *db)
    .await?;
    let kind = b.discount_kind.and_then(|word| word.parse().ok());
    let company = (b.company_name.zip(b.company_address)).zip(b.company_tin);
    let entries = sqlx::query_scalar!(
        "select id from to_settle where booking_id = $1 order by created_at, id",
        booking
    )
    .fetch_all(&mut *db)
    .await?;
    let mut record = BookingRecord {
        now,
        booking: line,
        channel: b.channel,
        made_at: b.made_at.to_jiff(),
        made_by: b.made_by,
        email: b.email,
        mobile: b.mobile,
        company: company.map(|((name, address), tin)| Company { name, address, tin }),
        discount: kind
            .zip(b.discount_id_number)
            .map(|(kind, id_number)| Discount { kind, id_number }),
        amounts: rules::amounts(b.listed, kind),
        payments: payments(db, booking).await?,
        documents: bookings::documents(db, booking).await?,
        paper_needed: b.paper_needed,
        paper_number: b.paper_number,
        paper_date: b.paper_date.map(|day| day.to_jiff()),
        to_settle: settle_lines(db, &entries).await?,
        emails: emails(db, booking).await?,
        history: activity::history(db, booking).await?,
        may: Vec::new(),
        hours_to_move: None,
    };
    // The move itself asks the same, so the two cannot disagree.
    let paid = Paid::of(db, booking).await?;
    let can_move = paid.may_move(&record.booking).is_ok();
    record.hours_to_move = can_move.then_some(paid.hours.len());
    record.may = may(&record, me);
    Ok(record)
}

/// What this person may do right now. The calls themselves check it again.
fn may(r: &BookingRecord, me: &Me) -> Vec<&'static str> {
    let b = &r.booking;
    let confirmed = b.state == "confirmed";
    let to_settle = r.to_settle.iter().any(|entry| entry.closed.is_none());
    let money_left = |p: &PaymentOfBooking| p.amount_arrived.is_some_and(|m| m > p.refunded_total);
    let unmarked = b.checked_in_at.is_none() && b.missed_at.is_none();
    let invoiced = r.documents.iter().any(|d| d.kind == "invoice");
    let all = [
        ("move", r.hours_to_move.is_some()),
        (
            "refund",
            to_settle || (confirmed && r.payments.iter().any(money_left)),
        ),
        ("reverse", confirmed && me.is_owner()),
        (
            "missed",
            confirmed && unmarked && rules::can_mark_missed(b.slot.starts_at, r.now),
        ),
        ("undo_missed", confirmed && b.missed_at.is_some()),
        ("undo_check_in", confirmed && b.checked_in_at.is_some()),
        (
            "send_again",
            r.email.is_some() && (confirmed || !r.emails.is_empty()),
        ),
        ("paper_number", r.paper_needed && r.paper_number.is_none()),
        ("correct_invoice", confirmed && invoiced && me.is_owner()),
    ];
    let allowed = all.into_iter().filter(|(_, yes)| *yes);
    allowed.map(|(what, _)| what).collect()
}

async fn payments(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Vec<PaymentOfBooking>> {
    let rows = sqlx::query!(
        r#"select p.id, p.purpose, p.method, p.reference_number, p.amount_due, p.amount_arrived, p.refunded_total,
             p.sent_at, p.decision, p.decided_at, p.reject_reason, p.note, coalesce(s.name, 'system') as "by!"
           from payment p left join staff s on s.id = p.decided_by where p.booking_id = $1 order by p.sent_at, p.id"#,
        booking
    )
    .fetch_all(db)
    .await?;
    let payment = rows.into_iter().map(|p| PaymentOfBooking {
        id: p.id,
        purpose: p.purpose,
        method: p.method,
        reference_number: p.reference_number,
        amount_due: p.amount_due,
        amount_arrived: p.amount_arrived.map(rules::two_places),
        refunded_total: rules::two_places(p.refunded_total),
        sent_at: p.sent_at.to_jiff(),
        decision: p.decision.zip(p.decided_at).map(|(what, at)| Decision {
            what,
            by: p.by,
            at: at.to_jiff(),
            reject_reason: p.reject_reason,
            note: p.note,
        }),
    });
    Ok(payment.collect())
}

async fn emails(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Vec<EmailLine>> {
    let rows = sqlx::query!(
        "select id, kind, to_address, state, created_at, sent_at from email where booking_id = $1 order by created_at, id",
        booking
    )
    .fetch_all(db)
    .await?;
    let email = rows.into_iter().map(|e| EmailLine {
        id: e.id,
        kind: e.kind,
        to: e.to_address,
        state: e.state,
        created_at: e.created_at.to_jiff(),
        sent_at: e.sent_at.map(|t| t.to_jiff()),
    });
    Ok(email.collect())
}

/// Entries of the To settle list with these ids, in this order, with two questions to the database.
pub async fn settle_lines(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<Vec<SettleLine>> {
    let rows = sqlx::query!(
        r#"select t.id, t.booking_id, t.why, t.amount, t.created_at, t.closed_at, t.closed_how, t.note, b.mobile, b.email,
             p.method, p.purpose, coalesce(s.name, 'system') as "by!"
           from unnest($1::uuid[]) with ordinality as wanted(id, place)
           join to_settle t on t.id = wanted.id join booking b on b.id = t.booking_id
             join payment p on p.id = t.payment_id left join staff s on s.id = t.closed_by
           order by wanted.place"#,
        ids
    )
    .fetch_all(&mut *db)
    .await?;
    let bookings: Vec<_> = rows.iter().map(|t| t.booking_id).collect();
    let bookings = bookings::lines(db, &bookings).await?;
    let entry = rows
        .into_iter()
        .zip(bookings)
        .map(|(t, booking)| SettleLine {
            id: t.id,
            booking,
            why: t.why,
            amount: t.amount,
            method: t.method,
            purpose: t.purpose,
            created_at: t.created_at.to_jiff(),
            mobile: t.mobile,
            email: t.email,
            closed: t.closed_how.zip(t.closed_at).map(|(how, at)| Closed {
                how,
                by: t.by,
                at: at.to_jiff(),
                note: t.note,
            }),
        });
    Ok(entry.collect())
}
