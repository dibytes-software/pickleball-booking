//! What players' pages and the counter share: taking and freeing hours, confirming, and showing a booking in one line.
//!
//! Order of locks in every transaction: booking (and its payment), court_hour, number_series, activity_log. The log
//! comes last, because its writers wait for each other.
//!
//! Whoever has locked a booking never frees the hours of somebody else's hold, because its owner may wait for the
//! booking. `sweep` does that before the transaction.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::input::{self, Keyed};
use rules::{Amounts, Channel, DiscountKind, Money, SelectionProblem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::error::check;
use crate::mail::{self, Letter};
use crate::{Problem, auth, sales, venue};

/// `Slot` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize)]
pub struct Slot {
    pub court_id: i32,
    pub court: String,
    pub day: jiff::civil::Date,
    pub hours: Vec<Timestamp>,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

/// `BookingLine` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize)]
pub struct BookingLine {
    #[serde(skip)]
    pub id: Uuid,
    pub code: String,
    pub state: String,
    pub name: String,
    pub slot: Slot,
    pub total: Money,
    pub checked_in_at: Option<Timestamp>,
    pub missed_at: Option<Timestamp>,
}

/// `Company` in web/src/lib/api.ts. A field that is missing counts as empty.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Company {
    pub name: String,
    pub address: String,
    pub tin: String,
}

impl Company {
    /// Cleaned. Use it only when `wrong` is still empty at the end.
    pub fn checked(&self, wrong: &mut BTreeMap<&'static str, String>) -> Self {
        let name = check(wrong, "company.name", input::company_name(&self.name));
        let address = input::company_address(&self.address);
        let address = check(wrong, "company.address", address);
        let tin = check(wrong, "company.tin", input::tin(&self.tin));
        Self {
            name: name.unwrap_or_default(),
            address: address.unwrap_or_default(),
            tin: tin.unwrap_or_default(),
        }
    }
}

/// `Discount` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discount {
    pub kind: DiscountKind,
    #[serde(default)]
    pub id_number: String,
}

impl Discount {
    /// Cleaned. Use it only when `wrong` is still empty at the end.
    pub fn checked(&self, wrong: &mut BTreeMap<&'static str, String>) -> Self {
        let id_number = input::discount_id(&self.id_number);
        let id_number = check(wrong, "discount.id_number", id_number);
        Self {
            kind: self.kind,
            id_number: id_number.unwrap_or_default(),
        }
    }
}

/// `Decision` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    /// "approved" or "rejected".
    pub what: String,
    pub by: String,
    pub at: Timestamp,
    pub reject_reason: Option<String>,
    pub note: Option<String>,
}

/// Rows on one page of a list.
pub const PAGE: usize = 50;

/// `Page` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub rows: Vec<T>,
    pub next: Option<String>,
}

/// `DocumentLine` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize)]
pub struct DocumentLine {
    pub id: Uuid,
    pub kind: String,
    pub number: Option<i32>,
    pub issued_at: Timestamp,
    pub total: Money,
    pub corrects: Option<i32>,
}

/// Invoices, credit memos and payment receipts of a booking, oldest first.
pub async fn documents(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Vec<DocumentLine>> {
    let rows = sqlx::query!(
        r#"select d.id, d.kind, d.number, d.issued_at, d.total, c.number as "corrects?"
           from sales_document d left join sales_document c on c.id = d.corrects
           where d.booking_id = $1 order by d.issued_at, d.id"#,
        booking
    )
    .fetch_all(db)
    .await?;
    let line = rows.into_iter().map(|r| DocumentLine {
        id: r.id,
        kind: r.kind,
        number: r.number,
        issued_at: r.issued_at.to_jiff(),
        total: r.total,
        corrects: r.corrects,
    });
    Ok(line.collect())
}

/// A booking that is about to be made. Fields and limits are already checked.
pub struct New {
    /// "held" or "confirmed".
    pub state: &'static str,
    pub channel: Channel,
    /// `None`: any court that is free for all hours.
    pub court: Option<i32>,
    /// In order of time, accepted by `rules::check_selection`.
    pub hours: Vec<Timestamp>,
    pub name: String,
    pub email: Option<Keyed>,
    pub mobile: Option<Keyed>,
    pub company: Option<Company>,
    pub discount: Option<Discount>,
    /// Staff looked at the card already.
    pub card_seen: bool,
    pub made_by: Option<i32>,
}

/// What a booking got when it was made.
pub struct Made {
    pub id: Uuid,
    pub code: String,
    /// For the private link.
    pub secret: [u8; 32],
    pub total: Money,
}

/// Writes a booking with the prices of this moment and takes its hours. `None`: at least one hour is taken, or the
/// court is not in use. Then roll back, because the booking stands there without a court.
pub async fn make(
    db: &mut PgConnection,
    now: Timestamp,
    new: &New,
) -> Result<Option<Made>, Problem> {
    let prices = venue::prices(db).await?;
    let each: Option<Vec<Money>> = new.hours.iter().map(|hour| prices.price(*hour)).collect();
    // An hour without a price is not for sale.
    let (Some(each), Some(listed)) = (each, prices.total(&new.hours)) else {
        return Err(not_for_sale(SelectionProblem::Closed));
    };
    let courts = venue::courts(db).await?;
    // With "Any" the booking needs a court before it can take one, so it starts with the first.
    let first = courts
        .iter()
        .map(|c| c.id)
        .find(|id| new.court.is_none_or(|wish| wish == *id));
    let Some(first) = first else {
        return Ok(None);
    };
    let made = insert(db, now, new, listed, first).await?;
    // Nobody else knows the new booking yet, so nobody can wait for it.
    free_ran_out(db, now, Some(&new.hours)).await?;
    let Some(court) = take_hours(db, made.id, new.court, &new.hours).await? else {
        return Ok(None);
    };
    if court != first {
        sqlx::query!(
            "update booking set court_id = $2 where id = $1",
            made.id,
            court
        )
        .execute(&mut *db)
        .await?;
    }
    write_lines(db, made.id, court, &new.hours, &each).await?;
    Ok(Some(made))
}

/// Why these hours cannot be booked, as an answer.
pub fn not_for_sale(why: SelectionProblem) -> Problem {
    Problem::refused("hours", why.to_string())
}

/// `QuoteRequest` in web/src/lib/api.ts.
#[derive(Debug, Deserialize)]
pub struct QuoteRequest {
    pub hours: Vec<Timestamp>,
    pub discount: Option<DiscountKind>,
}

/// `Quote` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct Quote {
    pub amounts: Amounts,
    pub lines: Vec<PricedHour>,
}

#[derive(Debug, Serialize)]
pub struct PricedHour {
    pub starts_at: Timestamp,
    pub price: Money,
}

/// The price before anything is taken, for players and at the counter.
pub async fn quote(
    db: &mut PgConnection,
    now: Timestamp,
    wish: QuoteRequest,
    channel: Channel,
) -> Result<Quote, Problem> {
    let mut hours = wish.hours;
    hours.sort_unstable();
    let opening = venue::opening(db).await?;
    rules::check_selection(now, &opening, &hours, channel).map_err(not_for_sale)?;
    let prices = venue::prices(db).await?;
    let line = |starts_at: &Timestamp| {
        Some(PricedHour {
            starts_at: *starts_at,
            price: prices.price(*starts_at)?,
        })
    };
    let lines: Option<Vec<_>> = hours.iter().map(line).collect();
    // An hour without a price is not for sale.
    let (Some(lines), Some(listed)) = (lines, prices.total(&hours)) else {
        return Err(not_for_sale(SelectionProblem::Closed));
    };
    Ok(Quote {
        amounts: rules::amounts(listed, wish.discount),
        lines,
    })
}

/// The hours of a booking one by one, each with the price that stays.
pub async fn write_lines(
    db: &mut PgConnection,
    booking: Uuid,
    court: i32,
    hours: &[Timestamp],
    prices: &[Money],
) -> sqlx::Result<()> {
    let starts: Vec<_> = hours.iter().map(|hour| hour.to_sqlx()).collect();
    sqlx::query!(
        "insert into booking_line (booking_id, starts_at, court_id, price)
         select $1, starts_at, $2, price from unnest($3::timestamptz[], $4::numeric[]) as priced(starts_at, price)",
        booking,
        court,
        &starts,
        prices,
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn insert(
    db: &mut PgConnection,
    now: Timestamp,
    new: &New,
    listed: Money,
    court: i32,
) -> Result<Made, Problem> {
    let (Some(first), Some(last)) = (new.hours.first(), new.hours.last()) else {
        return Err(not_for_sale(SelectionProblem::NoHours));
    };
    let (company, discount) = (new.company.as_ref(), new.discount.as_ref());
    let amounts = rules::amounts(listed, discount.map(|d| d.kind));
    let (id, secret) = (Uuid::now_v7(), auth::new_secret());
    loop {
        let code = new_code(db).await?;
        let written = sqlx::query!(
            "insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key,
               company_name, company_address, company_tin, discount_kind, discount_id_number, card_seen_at, court_id,
               starts_at, ends_at, play_day, listed, before_vat, discount, vat, total, made_at, made_by, hold_ends_at)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21,
               $22, $23, $24, $25, $26, $27, $28)
             on conflict (code) do nothing",
            id,
            code,
            &secret[..],
            new.state,
            new.channel.as_str(),
            new.name,
            new.email.as_ref().map(|email| email.value.as_str()),
            new.email.as_ref().map(|email| email.key.as_str()),
            new.mobile.as_ref().map(|mobile| mobile.value.as_str()),
            new.mobile.as_ref().map(|mobile| mobile.key.as_str()),
            company.map(|c| c.name.as_str()),
            company.map(|c| c.address.as_str()),
            company.map(|c| c.tin.as_str()),
            discount.map(|d| d.kind.as_str()),
            discount.map(|d| d.id_number.as_str()),
            new.card_seen.then_some(now.to_sqlx()),
            court,
            first.to_sqlx(),
            (*last + jiff::SignedDuration::from_hours(1)).to_sqlx(),
            rules::day_of(*first).to_sqlx(),
            amounts.listed,
            amounts.before_vat,
            amounts.discount,
            amounts.vat,
            amounts.total,
            now.to_sqlx(),
            new.made_by,
            (new.state == "held").then(|| rules::hold_ends_at(now).to_sqlx()),
        )
        .execute(&mut *db)
        .await?;
        // Someone may have drawn the same code at the same moment. Then the table keeps the first, and we draw again.
        if written.rows_affected() == 1 {
            return Ok(Made {
                id,
                code,
                secret,
                total: amounts.total,
            });
        }
    }
}

/// The bookings with these ids, in this order, with one question to the database.
pub async fn lines(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<Vec<BookingLine>> {
    let rows = sqlx::query!(
        r#"select b.id, b.code, b.state, b.name, b.total, b.court_id, c.name as court, b.starts_at, b.ends_at,
             b.play_day, b.checked_in_at, b.missed_at,
             coalesce(nullif(array(select l.starts_at from booking_line l
                                   where l.booking_id = b.id and l.lost_at is null order by 1), '{}'),
                      array(select l.starts_at from booking_line l where l.booking_id = b.id order by 1)) as "hours!"
           from unnest($1::uuid[]) with ordinality as wanted(id, place)
           join booking b on b.id = wanted.id join court c on c.id = b.court_id
           order by wanted.place"#,
        ids,
    )
    .fetch_all(db)
    .await?;
    let line = rows.into_iter().map(|r| BookingLine {
        id: r.id,
        code: r.code,
        state: r.state,
        name: r.name,
        total: r.total,
        checked_in_at: r.checked_in_at.map(|t| t.to_jiff()),
        missed_at: r.missed_at.map(|t| t.to_jiff()),
        slot: Slot {
            court_id: r.court_id,
            court: r.court,
            day: r.play_day.to_jiff(),
            hours: r.hours.into_iter().map(|t| t.to_jiff()).collect(),
            starts_at: r.starts_at.to_jiff(),
            ends_at: r.ends_at.to_jiff(),
        },
    });
    Ok(line.collect())
}

/// What the hours cost that the booking is still paid for: all but those that a block took. An hour whose entry on
/// To settle was closed with a note, without money back, still counts. `rules::to_pay_without_card` makes of it what
/// the player pays at the door when the card is missing.
pub async fn paid_for(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Amounts> {
    let b = sqlx::query!(
        r#"select b.discount_kind,
             (select coalesce(sum(l.price), 0) from booking_line l where l.booking_id = b.id and (l.lost_at is null
                or exists (select from to_settle t where t.booking_id = b.id and t.created_at = l.lost_at
                             and t.closed_how = 'other'))) as "listed!"
           from booking b where b.id = $1"#,
        booking
    )
    .fetch_one(db)
    .await?;
    let kind = b.discount_kind.and_then(|kind| kind.parse().ok());
    Ok(rules::amounts(b.listed, kind))
}

/// Locks a booking until the end of the transaction. Every change starts with this.
pub async fn lock(db: &mut PgConnection, code: &str) -> Result<Uuid, Problem> {
    let id = sqlx::query_scalar!("select id from booking where code = $1 for update", code)
        .fetch_optional(db)
        .await?;
    id.ok_or_else(Problem::not_found)
}

/// Gives these hours to the booking on one court, and says on which. `None`: someone else has at least one of them;
/// then nothing is taken. Without a wish for a court, the first one that is free for all hours is taken.
///
/// The key of `court_hour` decides who is first, not this function. A second claim waits for the first to finish.
/// A hold that ran out counts here until somebody has freed its hours: `make` does that, everybody else calls `sweep`
/// before the transaction.
pub async fn take_hours(
    db: &mut PgConnection,
    booking: Uuid,
    court: Option<i32>,
    hours: &[Timestamp],
) -> sqlx::Result<Option<i32>> {
    let starts: Vec<_> = hours.iter().map(|h| h.to_sqlx()).collect();
    let courts = venue::courts(db).await?;
    for court in courts
        .iter()
        .map(|c| c.id)
        .filter(|id| court.is_none_or(|wish| wish == *id))
    {
        // In order of time, so that two overlapping claims never wait for each other in a circle.
        let taken = sqlx::query!(
            "insert into court_hour (starts_at, court_id, booking_id)
             select h, $2, $3 from unnest($1::timestamptz[]) h order by h on conflict do nothing",
            &starts,
            court,
            booking,
        )
        .execute(&mut *db)
        .await?;
        // Somebody may have closed the court for good after the list was read. Whoever does that locks it, and so does
        // a new hour. So by now it is closed, or it stays open until this transaction is over.
        if taken.rows_affected() == hours.len() as u64
            && sqlx::query_scalar!("select active from court where id = $1", court)
                .fetch_one(&mut *db)
                .await?
        {
            return Ok(Some(court));
        }
        sqlx::query!(
            "delete from court_hour where booking_id = $1 and starts_at = any($2)",
            booking,
            &starts
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(None)
}

/// Frees all hours of a booking.
pub async fn free_hours(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<()> {
    sqlx::query!("delete from court_hour where booking_id = $1", booking)
        .execute(db)
        .await?;
    Ok(())
}

/// Ends holds whose 15 minutes are over: all of them, or those on certain hours.
async fn free_ran_out(
    db: &mut PgConnection,
    now: Timestamp,
    on: Option<&[Timestamp]>,
) -> sqlx::Result<()> {
    let on: Option<Vec<_>> = on.map(|hours| hours.iter().map(|h| h.to_sqlx()).collect());
    let ended = sqlx::query_scalar!(
        "update booking set state = 'ran_out' where id in (
           select b.id from booking b where b.state = 'held' and b.hold_ends_at <= $1
             and ($2::timestamptz[] is null
               or exists (select from court_hour h where h.booking_id = b.id and h.starts_at = any($2)))
           order by b.id for update)
         and state = 'held' returning id",
        now.to_sqlx(),
        on as _,
    )
    .fetch_all(&mut *db)
    .await?;
    sqlx::query!("delete from court_hour where booking_id = any($1)", &ended)
        .execute(db)
        .await?;
    Ok(())
}

/// A code nobody has. The table refuses a second one, so try again until it fits.
pub async fn new_code(db: &mut PgConnection) -> sqlx::Result<String> {
    loop {
        let code = rules::booking_code(rand::random());
        let used = sqlx::query_scalar!("select id from booking where code = $1", code)
            .fetch_optional(&mut *db)
            .await?;
        if used.is_none() {
            return Ok(code);
        }
    }
}

/// A new QR code for the door. The old one stays known, so that the door can say "This code was replaced".
pub async fn new_door_code(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
) -> sqlx::Result<()> {
    let now = now.to_sqlx();
    sqlx::query!(
        "update door_code set replaced_at = $2 where booking_id = $1 and replaced_at is null",
        booking,
        now
    )
    .execute(&mut *db)
    .await?;
    let token = auth::as_text(&auth::new_secret());
    sqlx::query!(
        "insert into door_code (token, booking_id, made_at) values ($1, $2, $3)",
        token,
        booking,
        now
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The money is there: confirmed, a code for the door, an invoice or payment receipt, and the email with both.
/// The caller has locked the booking, saved the decision about the payment, and writes the log afterwards.
pub async fn confirm(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
) -> Result<sales::Issued, Problem> {
    sqlx::query!(
        "update booking set state = 'confirmed' where id = $1",
        booking
    )
    .execute(&mut *db)
    .await?;
    new_door_code(db, now, booking).await?;
    let paper = sales::paper_for_sale(db, now, booking).await?;
    mail_paper(db, now, booking, paper.id).await?;
    Ok(paper)
}

/// The email with the QR code and this invoice or payment receipt, if the booking has an address. A paper that was in an
/// email before says REPRINT.
pub async fn mail_paper(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    paper: Uuid,
) -> sqlx::Result<()> {
    let b = sqlx::query!(
        r#"select b.email, exists (select from email m where m.booking_id = b.id and m.document_id = $2) as "again!"
           from booking b where b.id = $1"#,
        booking,
        paper
    )
    .fetch_one(&mut *db)
    .await?;
    let Some(to) = &b.email else {
        return Ok(());
    };
    let data = if b.again {
        json!({"reprint": true})
    } else {
        Value::Null
    };
    let letter = Letter {
        kind: "yours",
        to,
        booking: Some(booking),
        document: Some(paper),
        data,
        ..Default::default()
    };
    mail::queue(db, now, letter).await
}

/// Ends all holds whose 15 minutes are over, in a transaction of its own. Call it before the transaction that locks a
/// booking and then wants hours. The job behind GV-13 calls it every minute, so that pages and lists stay tidy.
pub async fn sweep(app: &crate::App) -> Result<(), Problem> {
    let mut tx = app.db.begin().await?;
    free_ran_out(&mut tx, app.clock.now(), None).await?;
    tx.commit().await?;
    Ok(())
}

/// Ids first, then `lines`: the pattern of every list. Kept here so that lists look the same everywhere.
pub async fn lines_of(db: &PgPool, ids: &[Uuid]) -> Result<Vec<BookingLine>, Problem> {
    let mut c = db.acquire().await?;
    Ok(lines(&mut c, ids).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Kit, manila};

    /// A bare held booking, without the checks of the page.
    async fn hold(
        kit: &Kit,
        court: Option<i32>,
        hours: &[Timestamp],
    ) -> Result<Option<i32>, sqlx::Error> {
        let now = kit.app.clock.now();
        let mut tx = kit.app.db.begin().await?;
        let (id, code) = (Uuid::now_v7(), new_code(&mut tx).await?);
        let ends = *hours.last().expect("hours") + jiff::SignedDuration::from_hours(1);
        sqlx::query!(
            "insert into booking (id, code, state, channel, name, court_id, starts_at, ends_at, play_day,
               listed, before_vat, discount, vat, total, made_at, hold_ends_at)
             values ($1, $2, 'held', 'online', 'Ana', 1, $3, $4, $5, 400, 357.14, 0, 42.86, 400, $6, $7)",
            id,
            code,
            hours[0].to_sqlx(),
            ends.to_sqlx(),
            rules::day_of(hours[0]).to_sqlx(),
            now.to_sqlx(),
            rules::hold_ends_at(now).to_sqlx(),
        )
        .execute(&mut *tx)
        .await?;
        free_ran_out(&mut tx, now, Some(hours)).await?;
        let court = take_hours(&mut tx, id, court, hours).await?;
        if court.is_some() {
            tx.commit().await?;
        }
        Ok(court)
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_29_neighbours_and_overlaps(db: PgPool) {
        let kit = Kit::venue(db).await;
        let at = |hour: &str| manila(&format!("2027-03-03 {hour}:00"));
        assert_eq!(
            hold(&kit, Some(2), &[at("19"), at("20")])
                .await
                .expect("db"),
            Some(2)
        );
        assert_eq!(
            hold(&kit, Some(2), &[at("20"), at("21")])
                .await
                .expect("db"),
            None
        );
        assert_eq!(hold(&kit, Some(2), &[at("21")]).await.expect("db"), Some(2));
        assert_eq!(hold(&kit, Some(3), &[at("20")]).await.expect("db"), Some(3));
        // No wish: the first court that is free for both hours.
        assert_eq!(
            hold(&kit, None, &[at("20"), at("21")]).await.expect("db"),
            Some(1)
        );
        assert_eq!(kit.count("select count(*) from court_hour").await, 6);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn many_at_once_and_exactly_one_gets_the_hour(db: PgPool) {
        let kit = Kit::venue(db).await;
        for round in 0..20 {
            let hours = [manila("2027-03-03 06:00") + jiff::SignedDuration::from_hours(round)];
            let all =
                futures_util::future::join_all((0..16).map(|_| hold(&kit, Some(1), &hours))).await;
            assert_eq!(
                all.iter().filter(|r| matches!(r, Ok(Some(1)))).count(),
                1,
                "round {round}"
            );
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_hold_that_ran_out_makes_room(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.at("2027-03-03 19:00:00");
        let nine = [manila("2027-03-03 21:00")];
        assert_eq!(hold(&kit, Some(1), &nine).await.expect("db"), Some(1));
        kit.at("2027-03-03 19:14:59");
        assert_eq!(hold(&kit, Some(1), &nine).await.expect("db"), None);
        kit.at("2027-03-03 19:15:00");
        assert_eq!(hold(&kit, Some(1), &nine).await.expect("db"), Some(1));
        assert_eq!(
            kit.count("select count(*) from booking where state = 'ran_out'")
                .await,
            1
        );
    }
}
