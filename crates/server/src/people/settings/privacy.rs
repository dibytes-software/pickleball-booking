//! What is stored about one person, and forgetting them on request (FR-60). Correcting is done on the booking itself.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use rules::{Kept, input, keep_until, words};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::bookings::{self, BookingLine};
use crate::error::{Sent, check};
use crate::once::Once;
use crate::{App, Problem};

/// Stands where a name was, so that no list shows an empty line.
pub const NO_NAME: &str = "Name deleted";

/// `PersonRequest` in web/src/lib/api.ts.
#[derive(Debug, Deserialize, Serialize)]
pub struct Person {
    email: Option<String>,
    mobile: Option<String>,
}

/// The form in which addresses and numbers are compared.
struct Keys {
    email: Option<String>,
    mobile: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Found {
    bookings: Vec<BookingLine>,
    pictures: i64,
    emails: i64,
    stays: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Deleted {
    cleared: Cleared,
    stays: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct Cleared {
    bookings: usize,
    pictures: u64,
    emails: u64,
}

pub async fn find(
    State(app): State<App>,
    Sent(person): Sent<Person>,
) -> Result<Json<Found>, Problem> {
    let keys = person.keys()?;
    let mut db = app.db.acquire().await?;
    let ids = sqlx::query_scalar!(
        "select id from booking where email_key = $1 or mobile_key = $2 order by starts_at desc, id",
        keys.email,
        keys.mobile
    )
    .fetch_all(&mut *db)
    .await?;
    let count = sqlx::query!(
        r#"select (select count(*) from screenshot s join payment p on p.id = s.payment_id
                   where p.booking_id = any($1)) as "pictures!",
             (select count(*) from email where to_address is not null
                and staff_id is null and (booking_id = any($1) or lower(to_address) = $2)) as "emails!""#,
        &ids,
        keys.email
    )
    .fetch_one(&mut *db)
    .await?;
    Ok(Json(Found {
        bookings: bookings::lines(&mut db, &ids).await?,
        pictures: count.pictures,
        emails: count.emails,
        stays: stays(&mut db, &ids).await?,
    }))
}

/// At once and in one step. The copies outside forget by age (NFR-11).
pub async fn delete(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(person): Sent<Person>,
) -> Result<Json<Value>, Problem> {
    let keys = person.keys()?;
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &person).await? {
        return Ok(Json(answer));
    }
    let ids = sqlx::query_scalar!(
        "select id from booking where email_key = $1 or mobile_key = $2 order by id for update",
        keys.email,
        keys.mobile
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut cleared = clear_contact(&mut tx, &ids).await?;
    clear_names(&mut tx, &ids).await?;
    cleared.emails += clear_other_emails(&mut tx, keys.email).await?;
    clear_answers(&mut tx, &ids).await?;
    let answer = Deleted {
        stays: stays(&mut tx, &ids).await?,
        cleared,
    };
    if !ids.is_empty() || answer.cleared.emails > 0 {
        let entry = Entry {
            by: By::Staff(&me),
            action: "person.deleted",
            booking: None,
            old: None,
            new: Some(json!(answer.cleared)),
            reason: None,
        };
        activity::write(&mut tx, now, entry).await?;
    }
    let answer = once.after(&mut tx, &answer).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

impl Person {
    fn keys(&self) -> Result<Keys, Problem> {
        let mut wrong = BTreeMap::new();
        let email = to_key(&mut wrong, "email", &self.email, input::email);
        let mobile = to_key(&mut wrong, "mobile", &self.mobile, input::mobile);
        if wrong.is_empty() && email.is_none() && mobile.is_none() {
            wrong.insert("email", "Type an email address or a mobile number".into());
        }
        if wrong.is_empty() {
            Ok(Keys { email, mobile })
        } else {
            Err(Problem::fields(wrong))
        }
    }
}

fn to_key(
    wrong: &mut BTreeMap<&'static str, String>,
    field: &'static str,
    typed: &Option<String>,
    rule: fn(&str) -> input::Checked<input::Keyed>,
) -> Option<String> {
    let typed = typed.as_deref().filter(|t| !t.trim().is_empty())?;
    check(wrong, field, rule(typed)).map(|keyed| keyed.key)
}

/// Email, mobile number, private link, screenshots, and the addresses in emails about these bookings. The caller has
/// locked the bookings. Fingerprints and reference numbers stay, to catch reuse.
pub(super) async fn clear_contact(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<Cleared> {
    sqlx::query!(
        "update booking set email = null, email_key = null, mobile = null, mobile_key = null, link_secret = null,
           old_links = '{}'
         where id = any($1)",
        ids
    )
    .execute(&mut *db)
    .await?;
    let pictures = sqlx::query!(
        "delete from screenshot where payment_id in (select id from payment where booking_id = any($1))",
        ids
    )
    .execute(&mut *db)
    .await?;
    // An email that still waits has nowhere to go any more.
    let emails = sqlx::query!(
        "update email set to_address = null, data = '{}', next_try_at = null,
           state = case state when 'waiting' then 'not_sent' else state end
         where booking_id = any($1) and staff_id is null and to_address is not null",
        ids
    )
    .execute(db)
    .await?;
    Ok(Cleared {
        bookings: ids.len(),
        pictures: pictures.rows_affected(),
        emails: emails.rows_affected(),
    })
}

/// Names, companies and card numbers of those bookings among these where nothing was sold and no money waits on To
/// settle. The kind of a discount stays only where the table allows it without the number.
pub(super) async fn clear_names(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query!(
        "update booking b set name = $2, company_name = null, company_address = null, company_tin = null,
           discount_id_number = null, discount_kind = case when state in ('rejected', 'ran_out') then discount_kind end
         where id = any($1) and state in ('held', 'ran_out', 'rejected', 'refunded')
           and not exists (select from sales_document d where d.booking_id = b.id)
           and not exists (select from to_settle t where t.booking_id = b.id and t.closed_at is null)",
        ids,
        NO_NAME
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Emails that went to this address before it was corrected on a booking. One that still waits is for whoever has the
/// booking now, and mail/send.rs would send it to the address there. So it only gets that address.
async fn clear_other_emails(db: &mut PgConnection, email: Option<String>) -> sqlx::Result<u64> {
    let corrected = sqlx::query!(
        "update email e set to_address = b.email from booking b
         where b.id = e.booking_id and b.email is not null and e.state = 'waiting' and e.staff_id is null
           and lower(e.to_address) = $1",
        email
    )
    .execute(&mut *db)
    .await?;
    let emails = sqlx::query!(
        "update email set to_address = null, data = '{}', next_try_at = null,
           state = case state when 'waiting' then 'not_sent' else state end
         where staff_id is null and lower(to_address) = $1",
        email
    )
    .execute(db)
    .await?;
    Ok(corrected.rows_affected() + emails.rows_affected())
}

/// The saved answers to requests of the last 24 hours show whole bookings. Their keys stay, so that a form that is
/// sent again still changes nothing twice.
async fn clear_answers(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query!(
        "update request r set answer = null
         where exists (select from booking b where b.id = any($1) and strpos(r.answer::text, b.code) > 0)",
        ids
    )
    .execute(db)
    .await?;
    Ok(())
}

/// What stays of these bookings, in sentences.
async fn stays(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<Vec<String>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let kept = sqlx::query!(
        r#"select count(d.last) as "sold!", max(d.last) as last_sale,
             count(b.discount_id_number) filter (where d.last is not null) as "cards!",
             count(*) filter (where d.last is null and (b.state in ('to_check', 'confirmed', 'no_court')
               or exists (select from to_settle t where t.booking_id = b.id and t.closed_at is null))) as "waiting!",
             (select count(*) from payment p where p.booking_id = any($1)) as "payments!"
           from booking b
             left join lateral (select max(issued_on) as last from sales_document where booking_id = b.id) d on true
           where b.id = any($1)"#,
        ids
    )
    .fetch_one(db)
    .await?;
    let mut stays = Vec::new();
    if let Some(day) = kept.last_sale {
        let until = words::day_with_year(keep_until(Kept::TaxRecord, day.to_jiff()));
        let bookings = counted(kept.sold, "paid booking");
        stays.push(format!(
            "The name on {bookings}, with invoices and receipts, until {until}. The tax rules ask for it."
        ));
        if kept.cards > 0 {
            let cards = counted(kept.cards, "legal discount");
            stays.push(format!(
                "The ID number behind {cards}, as long as the invoice."
            ));
        }
    }
    if kept.waiting > 0 {
        let bookings = counted(kept.waiting, "booking");
        stays.push(format!(
            "The name on {bookings} whose payment is not settled yet."
        ));
    }
    if kept.payments > 0 {
        let payments = counted(kept.payments, "payment");
        stays.push(format!(
            "Amount, reference number and picture fingerprint of {payments} for 10 years. They belong to the books \
             and show when a proof is used twice."
        ));
    }
    stays.push(
        "The activity log for 10 years. Email addresses and mobile numbers are shortened in it. A name that was \
         corrected stands there as it was and as it is."
            .into(),
    );
    Ok(stays)
}

/// "1 payment", "2 payments"
fn counted(number: i64, what: &str) -> String {
    let s = if number == 1 { "" } else { "s" };
    format!("{number} {what}{s}")
}
