//! What players' pages and the counter share: taking and freeing hours, confirming, and showing a booking in one line.
//!
//! Order of locks in every transaction: booking (and its payment), court_hour, number_series, activity_log. The log
//! comes last, because its writers wait for each other.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{DiscountKind, Money, input};
use serde::{Deserialize, Serialize};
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
pub async fn take_hours(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    court: Option<i32>,
    hours: &[Timestamp],
) -> sqlx::Result<Option<i32>> {
    free_ran_out(db, now, Some(hours)).await?;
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
        if taken.rows_affected() == hours.len() as u64 {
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
pub async fn free_ran_out(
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
    let email = sqlx::query_scalar!(
        "update booking set state = 'confirmed' where id = $1 returning email",
        booking
    )
    .fetch_one(&mut *db)
    .await?;
    new_door_code(db, now, booking).await?;
    let paper = sales::paper_for_sale(db, now, booking).await?;
    if let Some(to) = &email {
        let letter = Letter {
            kind: "yours",
            to,
            booking: Some(booking),
            document: Some(paper.id),
            ..Default::default()
        };
        mail::queue(db, now, letter).await?;
    }
    Ok(paper)
}

/// The job behind GV-13: nobody needs it to get a free hour, but pages and lists stay tidy.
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
        let court = take_hours(&mut tx, now, id, court, hours).await?;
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
