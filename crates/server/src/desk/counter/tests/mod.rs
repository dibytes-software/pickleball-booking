//! The counter as its pages see it: requests with exact answers.

use axum::http::StatusCode;
use jiff_sqlx::ToSqlx;
use rules::{Channel, DiscountKind, input};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::bookings::{self, Discount, New};
use crate::testkit::{As, Kit, manila};

mod blocks;
mod check_in;
mod door;
mod find;
mod moves;
mod recheck;
mod walk_in;

/// A booking as the player's side leaves it: "held", "to_check", or "confirmed" after Ben approved the payment.
/// Its email is <name>@example.com. Gives the booking code.
async fn booked(
    kit: &Kit,
    state: &'static str,
    name: &str,
    court: i32,
    hours: &[&str],
    discount: Option<DiscountKind>,
) -> String {
    let now = kit.app.clock.now();
    let mut tx = kit.app.db.begin().await.expect("begin");
    let email = format!("{}@example.com", name.to_lowercase().replace(' ', "."));
    let new = New {
        state,
        channel: Channel::Online,
        court: Some(court),
        hours: hours.iter().map(|hour| manila(hour)).collect(),
        name: name.to_owned(),
        email: Some(input::email(&email).expect("email")),
        mobile: Some(input::mobile("0917 123 4567").expect("mobile")),
        company: None,
        discount: discount.map(|kind| Discount {
            kind,
            id_number: "SC-12345".to_owned(),
        }),
        card_seen: false,
        made_by: None,
    };
    let made = bookings::make(&mut tx, now, &new).await.expect("made");
    let made = made.expect("free hours");
    if state != "held" {
        let number = format!("GC {}", made.code.replace('-', " "));
        let number = input::reference_number(&number).expect("number");
        let approved = state == "confirmed";
        sqlx::query(
            "insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, arrived_on, sent_at,
               amount_arrived, decision, decided_by, decided_at)
             values ($1, $2, 'gcash', $3, $4, $5, $6, $7, case when $8 then $5 end, case when $8 then 'approved' end,
               case when $8 then (select id from staff where name = 'Ben') end, case when $8 then $7 end)",
        )
        .bind(Uuid::now_v7())
        .bind(made.id)
        .bind(number.value)
        .bind(number.key)
        .bind(made.total)
        .bind(rules::day_of(now).to_sqlx())
        .bind(now.to_sqlx())
        .bind(approved)
        .execute(&mut *tx)
        .await
        .expect("payment");
        sqlx::query("update booking set proof_at = $2 where id = $1")
            .bind(made.id)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await
            .expect("proof");
        if approved {
            bookings::confirm(&mut tx, now, made.id)
                .await
                .expect("confirmed");
        }
    }
    tx.commit().await.expect("commit");
    made.code
}

/// Somebody online wants this hour. True when they get it.
async fn hold(kit: &Kit, court: i32, hour: &str) -> bool {
    let new = New {
        state: "held",
        channel: Channel::Online,
        court: Some(court),
        hours: vec![manila(hour)],
        name: "Carla".to_owned(),
        email: None,
        mobile: None,
        company: None,
        discount: None,
        card_seen: false,
        made_by: None,
    };
    let mut tx = kit.app.db.begin().await.expect("begin");
    let made = bookings::make(&mut tx, kit.app.clock.now(), &new).await;
    let got = made.expect("answer").is_some();
    if got {
        tx.commit().await.expect("commit");
    }
    got
}

/// POST /api/staff/bookings/{code}/{what}
async fn act(kit: &Kit, who: &As, code: &str, what: &str, body: Value) -> (StatusCode, Value) {
    let path = format!("/api/staff/bookings/{code}/{what}");
    kit.post(&path, who, body).await
}

async fn look(kit: &Kit, who: &As, code: &str) -> Value {
    let (status, record) = kit.get(&format!("/api/staff/bookings/{code}"), who).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    record
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_booking_shows_everything_about_it(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let hours = ["2027-03-03 19:00"];
    let code = booked(&kit, "confirmed", "Ana Cruz", 2, &hours, None).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);

    let r = look(&kit, &ben, &code).await;
    assert_eq!(r["booking"]["state"], "confirmed");
    assert_eq!(r["booking"]["slot"]["court"], "Court 2");
    assert_eq!(
        r["booking"]["slot"]["hours"],
        json!(["2027-03-03T11:00:00Z"])
    );
    assert_eq!(r["amounts"]["before_vat"], "357.14");
    assert_eq!(r["amounts"]["vat"], "42.86");
    assert_eq!(r["amounts"]["discount"], "0.00");
    assert_eq!(r["payments"][0]["refunded_total"], "0.00");
    assert_eq!(r["payments"][0]["decision"]["by"], "Ben");
    assert_eq!(r["documents"][0]["number"], 42);
    assert_eq!(r["emails"][0]["kind"], "yours");
    assert_eq!(r["emails"][0]["to"], "ana.cruz@example.com");
    assert_eq!(r["may"], json!(["move", "refund", "send_again"]));

    let r = look(&kit, &carla, &code).await;
    let all = json!(["move", "refund", "reverse", "send_again", "correct_invoice"]);
    assert_eq!(r["may"], all);

    let (status, _) = kit.get("/api/staff/bookings/XXX-XXX", &ben).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_day_shows_who_has_which_court(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(
        &kit,
        "confirmed",
        "Ana",
        2,
        &["2027-03-03 19:00", "2027-03-03 20:00"],
        None,
    )
    .await;
    booked(&kit, "held", "Leo", 1, &["2027-03-03 19:00"], None).await;
    booked(&kit, "to_check", "Mia", 3, &["2027-03-04 06:00"], None).await;

    let day = async |day: &str| {
        let mut db = kit.app.db.acquire().await.expect("connection");
        let day = day.parse().expect("day");
        let day = super::day(&mut db, kit.app.clock.now(), day).await;
        serde_json::to_value(day.expect("day")).expect("json")
    };
    let wednesday = day("2027-03-03").await;
    assert_eq!(
        (&wednesday["opens"], &wednesday["closes"]),
        (&json!(6), &json!(23))
    );
    assert_eq!(wednesday["courts"].as_array().map(Vec::len), Some(5));
    assert_eq!(wednesday["prices"].as_array().map(Vec::len), Some(17));
    assert_eq!(wednesday["prices"][0]["price"], "300.00");
    let taken = wednesday["taken"].as_array().expect("taken");
    let short: Vec<_> = taken
        .iter()
        .map(|h| (h["court_id"].as_i64(), h["what"].as_str()))
        .collect();
    let (one, two) = (Some(1), Some(2));
    assert_eq!(
        short,
        [
            (one, Some("held")),
            (two, Some("confirmed")),
            (two, Some("confirmed"))
        ]
    );
    assert_eq!(
        (&taken[1]["code"], &taken[1]["name"]),
        (&json!(code), &json!("Ana"))
    );
    assert_eq!(day("2027-03-04").await["taken"][0]["what"], "to_check");

    // At 15 minutes the hold is over, whether or not anybody has tidied up.
    kit.at("2027-03-03 17:15:00");
    assert_eq!(day("2027-03-03").await["taken"][0]["court_id"], 2);
}
