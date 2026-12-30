//! Helpers: bookings as the player's pages and the counter leave them behind.

use axum::http::StatusCode;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::{DiscountKind, Money};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::testkit::{As, Kit, manila};
use crate::{bookings, venue};

mod decide;
mod desk;
mod money_back;
mod settle;

/// A proof that waits for a clerk.
struct Proof<'a> {
    name: &'a str,
    court: i32,
    hours: &'a [&'a str],
    sent_at: &'a str,
    number: &'a str,
    kind: Option<DiscountKind>,
    /// The file as the player sent it.
    picture: Option<Vec<u8>>,
}

impl Default for Proof<'_> {
    /// Ana, Court 2, Wed 3 Mar, 7 to 8 PM, ₱400.00 by GCash.
    fn default() -> Self {
        Self {
            name: "Ana",
            court: 2,
            hours: &["2027-03-03 19:00"],
            sent_at: "2027-03-02 17:06",
            number: "1234 567 890123",
            kind: None,
            picture: None,
        }
    }
}

struct Waiting {
    booking: Uuid,
    payment: Uuid,
    code: String,
}

async fn proof(kit: &Kit, p: Proof<'_>) -> Waiting {
    let mut db = kit.admin.acquire().await.expect("connection");
    let hours: Vec<Timestamp> = p.hours.iter().map(|hour| manila(hour)).collect();
    let prices = venue::prices(&mut db).await.expect("prices");
    let amounts = rules::amounts(prices.total(&hours).expect("a price"), p.kind);
    let sent_at = manila(p.sent_at);
    let made = Waiting {
        booking: Uuid::now_v7(),
        payment: Uuid::now_v7(),
        code: bookings::new_code(&mut db).await.expect("code"),
    };
    let email = format!("{}@example.com", p.name.to_lowercase());
    sqlx::query!(
        "insert into booking (id, code, state, channel, name, email, email_key, mobile, mobile_key, discount_kind,
           discount_id_number, court_id, starts_at, ends_at, play_day, listed, before_vat, discount, vat, total,
           made_at, hold_ends_at, proof_at)
         values ($1, $2, 'to_check', 'online', $3, $4, $4, '09171234567', '639171234567', $5, $6, $7, $8, $9, $10,
           $11, $12, $13, $14, $15, $16, $16, $16)",
        made.booking,
        made.code,
        p.name,
        email,
        p.kind.map(|kind| kind.as_str()),
        p.kind.map(|_| "SC-0001"),
        p.court,
        hours[0].to_sqlx(),
        (hours[hours.len() - 1] + SignedDuration::from_hours(1)).to_sqlx(),
        rules::day_of(hours[0]).to_sqlx(),
        amounts.listed,
        amounts.before_vat,
        amounts.discount,
        amounts.vat,
        amounts.total,
        sent_at.to_sqlx(),
    )
    .execute(&mut *db)
    .await
    .expect("booking");
    for hour in &hours {
        sqlx::query!(
            "insert into booking_line (booking_id, starts_at, court_id, price) values ($1, $2, $3, $4)",
            made.booking,
            hour.to_sqlx(),
            p.court,
            prices.price(*hour).expect("a price")
        )
        .execute(&mut *db)
        .await
        .expect("line");
    }
    let court = bookings::take_hours(&mut db, sent_at, made.booking, Some(p.court), &hours).await;
    assert_eq!(court.expect("hours"), Some(p.court), "the hours are free");
    add_payment(&mut db, &made, &p, amounts.total).await;
    made
}

async fn add_payment(db: &mut sqlx::PgConnection, made: &Waiting, p: &Proof<'_>, due: Money) {
    let sent_at = manila(p.sent_at);
    let number = rules::input::reference_number(p.number).expect("number");
    let picture = p
        .picture
        .as_deref()
        .map(|file| pictures::take(file).expect("picture"));
    sqlx::query!(
        "insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, arrived_on,
           sent_at, file_hash, picture_print) values ($1, $2, 'gcash', $3, $4, $5, $6, $7, $8, $9)",
        made.payment,
        made.booking,
        number.value,
        number.key,
        due,
        rules::day_of(sent_at).to_sqlx(),
        sent_at.to_sqlx(),
        picture.as_ref().map(|picture| picture.sha256.to_vec()),
        picture.as_ref().map(|picture| picture.fingerprint.clone())
    )
    .execute(&mut *db)
    .await
    .expect("payment");
    if let Some(picture) = picture {
        sqlx::query!(
            "insert into screenshot (payment_id, mime, bytes) values ($1, $2, $3)",
            made.payment,
            picture.mime,
            picture.bytes
        )
        .execute(db)
        .await
        .expect("screenshot");
    }
}

/// Rain: these hours of a booking go to a block, and the money for them on the To settle list.
async fn close_court(kit: &Kit, w: &Waiting, lost: &[&str]) {
    let lost: Vec<_> = lost.iter().map(|hour| manila(hour).to_sqlx()).collect();
    let now = kit.app.clock.now().to_sqlx();
    let mut db = kit.admin.acquire().await.expect("connection");
    let block = Uuid::now_v7();
    sqlx::query!(
        "insert into block (id, court_ids, starts_at, ends_at, reason, made_at, made_by)
         select $1, array[court_id], starts_at, ends_at, 'rain', $2, 1 from booking where id = $3",
        block,
        now,
        w.booking
    )
    .execute(&mut *db)
    .await
    .expect("block");
    sqlx::query!(
        "update court_hour set booking_id = null, block_id = $1 where booking_id = $2 and starts_at = any($3)",
        block,
        w.booking,
        &lost
    )
    .execute(&mut *db)
    .await
    .expect("hours");
    sqlx::query!(
        "update booking_line set lost_at = $1 where booking_id = $2 and starts_at = any($3)",
        now,
        w.booking,
        &lost
    )
    .execute(&mut *db)
    .await
    .expect("lines");
    let b = sqlx::query!(
        r#"select listed, discount_kind,
             (select sum(price) from booking_line where booking_id = b.id and lost_at is null) as kept
           from booking b where id = $1"#,
        w.booking
    )
    .fetch_one(&mut *db)
    .await
    .expect("booking");
    let kind = b.discount_kind.and_then(|word| word.parse().ok());
    let kept = b.kept.unwrap_or_default();
    let back = rules::part_lost(&rules::amounts(b.listed, kind), kept, kind);
    if kept.is_zero() {
        sqlx::query!(
            "update booking set state = 'no_court', closed_by_venue = true where id = $1",
            w.booking
        )
        .execute(&mut *db)
        .await
        .expect("no court");
    }
    super::settle::add(
        &mut db,
        kit.app.clock.now(),
        w.booking,
        w.payment,
        "closed_court",
        back.total,
    )
    .await
    .expect("to settle");
}

/// A senior without a card paid the rest of the full price in cash at the door: ₱285.71 and ₱114.29.
async fn pay_difference(kit: &Kit, w: &Waiting) {
    sqlx::query!(
        "insert into payment (id, booking_id, purpose, method, amount_due, amount_arrived, arrived_on, sent_at,
           decision, decided_by, decided_at)
         select $1, booking_id, 'difference', 'cash', 114.29, 114.29, arrived_on, sent_at, decision, 1, decided_at
         from payment where id = $2",
        Uuid::now_v7(),
        w.payment
    )
    .execute(&kit.admin)
    .await
    .expect("difference");
    sqlx::query!(
        "update booking set discount_kind = null, discount_id_number = null, before_vat = 357.14, discount = 0,
           vat = 42.86, total = 400 where id = $1",
        w.booking
    )
    .execute(&kit.admin)
    .await
    .expect("full price");
}

/// One step of a clerk with this payment, such as "approve".
async fn step(kit: &Kit, who: &As, w: &Waiting, step: &str, body: Value) -> (StatusCode, Value) {
    kit.post(
        &format!("/api/staff/payments/{}/{step}", w.payment),
        who,
        body,
    )
    .await
}

async fn approve(kit: &Kit, who: &As, w: &Waiting, amount: &str) -> (StatusCode, Value) {
    step(kit, who, w, "approve", json!({"amount_arrived": amount})).await
}

async fn reject(
    kit: &Kit,
    who: &As,
    w: &Waiting,
    reason: &str,
    amount: &str,
) -> (StatusCode, Value) {
    let body = json!({"reason": reason, "amount_arrived": amount});
    step(kit, who, w, "reject", body).await
}

async fn record(kit: &Kit, who: &As, w: &Waiting) -> Value {
    let path = format!("/api/staff/payments/{}", w.payment);
    let (status, record) = kit.get(&path, who).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    record
}

async fn state(kit: &Kit, w: &Waiting) -> String {
    sqlx::query_scalar!("select state from booking where id = $1", w.booking)
        .fetch_one(&kit.admin)
        .await
        .expect("state")
}

/// The open entries of the To settle list as (code, why, amount), oldest first.
async fn to_settle(kit: &Kit, who: &As) -> Vec<(String, String, String)> {
    let (status, list) = kit.get("/api/staff/to-settle", who).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let text = |value: &Value| value.as_str().expect("text").to_owned();
    let rows = list["rows"].as_array().expect("rows").iter();
    rows.map(|row| {
        (
            text(&row["booking"]["code"]),
            text(&row["why"]),
            text(&row["amount"]),
        )
    })
    .collect()
}

/// Kinds of the emails to this player, in order.
async fn emails(kit: &Kit, w: &Waiting) -> Vec<String> {
    sqlx::query_scalar!(
        "select kind from email where booking_id = $1 order by created_at, id",
        w.booking
    )
    .fetch_all(&kit.admin)
    .await
    .expect("emails")
}

fn entry(w: &Waiting, why: &str, amount: &str) -> (String, String, String) {
    (w.code.clone(), why.to_owned(), amount.to_owned())
}
