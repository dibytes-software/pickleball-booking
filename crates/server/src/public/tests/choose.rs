//! The venue, its free hours and the price before anything is held.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::{block, held, refusal};
use crate::testkit::{As, Kit, manila};

fn hour<'a>(day: &'a Value, at: &str) -> &'a Value {
    let starts_at = json!(manila(at));
    let hours = day["hours"].as_array().expect("hours");
    let hour = hours.iter().find(|h| h["starts_at"] == starts_at);
    hour.expect("an opening hour")
}

async fn day(kit: &Kit, day: &str) -> Value {
    let (status, answer) = kit.get(&format!("/api/days/{day}"), &As::Player).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_1_free_hours_at_a_glance(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:15:00");
    for court in 1..=3 {
        held(&kit, court as usize, court, &["2027-03-03 19:00"]).await;
    }
    let today = day(&kit, "2027-03-03").await;
    assert_eq!(today["courts"].as_array().expect("courts").len(), 5);
    assert_eq!(today["hours"].as_array().expect("hours").len(), 17);
    assert_eq!(today["closed"], Value::Null);
    assert_eq!(today["next_free_day"], Value::Null);
    let seven = json!({"starts_at": "2027-03-03T11:00:00Z", "price": "400.00", "bookable": true, "free_courts": [4, 5]});
    assert_eq!(hour(&today, "2027-03-03 19:00"), &seven);
    // The running hour and the ones before it.
    assert_eq!(hour(&today, "2027-03-03 17:00")["bookable"], false);
    assert_eq!(hour(&today, "2027-03-03 06:00")["bookable"], false);
    assert_eq!(hour(&today, "2027-03-03 18:00")["bookable"], true);

    for court in 4..=5 {
        held(&kit, court as usize, court, &["2027-03-03 19:00"]).await;
    }
    let today = day(&kit, "2027-03-03").await;
    let full = hour(&today, "2027-03-03 19:00");
    assert_eq!(full["bookable"], false);
    assert_eq!(full["free_courts"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_full_day_names_the_next_free_one(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 21:30:00");
    let all = [1, 2, 3, 4, 5];
    for court in all {
        held(&kit, court as usize, court, &["2027-03-03 22:00"]).await;
    }
    block(&kit, &all, "2027-03-04 06:00", "2027-03-04 23:00").await;
    let today = day(&kit, "2027-03-03").await;
    assert_eq!(today["closed"], Value::Null, "full, but not closed");
    assert_eq!(today["next_free_day"], "2027-03-05");
    // The 15 minutes of all five are over. Nobody has tidied up yet.
    kit.at("2027-03-03 21:45:00");
    let today = day(&kit, "2027-03-03").await;
    let ten = hour(&today, "2027-03-03 22:00");
    assert_eq!(ten["free_courts"], json!(all));
    assert_eq!(today["next_free_day"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_closed_day_says_why(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:15:00");
    let all = [1, 2, 3, 4, 5];
    block(&kit, &all, "2027-03-03 18:00", "2027-03-03 23:00").await;
    sqlx::query("delete from opening_hours where weekday = 4")
        .execute(&kit.admin)
        .await
        .expect("closed on Thursdays");
    let wednesday = day(&kit, "2027-03-03").await;
    assert_eq!(wednesday["closed"], "blocked");
    assert_eq!(wednesday["next_free_day"], "2027-03-05");
    let thursday = day(&kit, "2027-03-04").await;
    assert_eq!(thursday["closed"], "no_hours");
    assert_eq!(thursday["hours"], json!([]));
    assert_eq!(thursday["next_free_day"], "2027-03-05");
}

#[sqlx::test(migrations = "../../migrations")]
async fn days_reach_from_today_to_day_30(db: PgPool) {
    let kit = Kit::venue(db).await;
    day(&kit, "2027-03-01").await;
    day(&kit, "2027-03-31").await;
    for outside in ["2027-02-28", "2027-04-01"] {
        let path = format!("/api/days/{outside}");
        let answer = kit.get(&path, &As::Player).await;
        assert_eq!(refusal(&answer), (400, "outside"));
    }
    let answer = kit.get("/api/days/tomorrow", &As::Player).await;
    assert_eq!(refusal(&answer), (404, "not_found"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn booking_stays_closed_until_the_setup_is_finished(db: PgPool) {
    let kit = Kit::empty(db.clone()).await;
    let (status, venue) = kit.get("/api/venue", &As::Player).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(venue["open"], false);
    assert_eq!(venue["trade_name"], "");
    assert_eq!(venue["no_owner"], true);

    let kit = Kit::venue(db).await;
    sqlx::query("update venue set opened_at = null")
        .execute(&kit.admin)
        .await
        .expect("not finished");
    let (_, venue) = kit.get("/api/venue", &As::Player).await;
    let nothing = vec![Value::Null; 24];
    let expected = json!({
        "now": "2027-03-01T01:00:00Z", "open": false, "test_copy": false, "home": true, "no_owner": false,
        "trade_name": "Test Courts",
        "registered_name": "", "public_address": "", "phone": "", "email": "", "how_to_complain": "", "photo": null,
        "certificate": {"picture_id": null, "number": null}, "opening_hours": [],
        "prices": {"weekday": nothing, "weekend": nothing}, "marked_dates": [], "last_day": "2027-03-31",
    });
    assert_eq!(venue, expected);

    let hours = ["2027-03-03 19:00"];
    let hold = kit.post("/api/bookings", &As::Player, kit.ana(&hours));
    assert_eq!(refusal(&hold.await), (409, "not_open"));
    let day = kit.get("/api/days/2027-03-03", &As::Player).await;
    assert_eq!(refusal(&day), (409, "not_open"));
    let wish = json!({"hours": [manila(hours[0])], "discount": null});
    let quote = kit.post("/api/quote", &As::Player, wish).await;
    assert_eq!(refusal(&quote), (409, "not_open"));
    assert_eq!(kit.count("select count(*) from booking").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_47_public_details_of_the_business(db: PgPool) {
    let kit = Kit::venue(db).await;
    sqlx::query(
        "insert into marked_date (day) values ('2027-02-25'), ('2027-03-25'), ('2027-12-25')",
    )
    .execute(&kit.admin)
    .await
    .expect("holidays");
    let (_, venue) = kit.get("/api/venue", &As::Player).await;
    assert_eq!(venue["open"], true);
    assert_eq!(venue["registered_name"], "Test Courts Inc.");
    assert_eq!(venue["public_address"], "1 Sample Street, Makati City");
    assert_eq!(venue["phone"], "0917 000 0000");
    assert_eq!(venue["email"], "desk@example.com");
    let complain = "Write to desk@example.com or call us.";
    assert_eq!(venue["how_to_complain"], complain);
    let picture = "00000000-0000-7000-8000-000000000001";
    let photo = json!({"id": picture, "width": 1, "height": 1});
    assert_eq!(venue["photo"], photo);
    let certificate = json!({"picture_id": picture, "number": null});
    assert_eq!(venue["certificate"], certificate);
    let hours = venue["opening_hours"].as_array().expect("hours");
    assert_eq!(hours.len(), 7);
    assert_eq!(hours[0], json!({"weekday": 1, "opens": 6, "closes": 23}));
    assert_eq!(venue["prices"]["weekday"][5], Value::Null);
    assert_eq!(venue["prices"]["weekday"][15], "300.00");
    assert_eq!(venue["prices"]["weekday"][16], "400.00");
    assert_eq!(venue["prices"]["weekend"][6], "450.00");
    assert_eq!(venue["marked_dates"], json!(["2027-03-25"]));
    assert_eq!(venue["last_day"], "2027-03-31");
}

async fn quoted(kit: &Kit, hours: &[&str], discount: Value) -> Value {
    let hours: Vec<_> = hours.iter().map(|h| manila(h)).collect();
    let wish = json!({"hours": hours, "discount": discount});
    let (status, quote) = kit.post("/api/quote", &As::Player, wish).await;
    assert_eq!(status, StatusCode::OK, "{quote}");
    quote
}

/// listed, before VAT, discount, VAT, total, sales with VAT, sales free of VAT
fn amounts(a: &str) -> Value {
    let a: Vec<_> = a.split(' ').collect();
    json!({
        "listed": a[0], "before_vat": a[1], "discount": a[2], "vat": a[3], "total": a[4], "vatable_sales": a[5],
        "vat_exempt_sales": a[6],
    })
}

const SEVEN: &[&str] = &["2027-03-03 19:00"];
const SEVEN_TO_TEN: &[&str] = &["2027-03-03 19:00", "2027-03-03 20:00", "2027-03-03 21:00"];
const THREE_TO_FIVE: &[&str] = &["2027-03-03 15:00", "2027-03-03 16:00"];

#[sqlx::test(migrations = "../../migrations")]
async fn gv_01_two_prices_in_one_booking(db: PgPool) {
    let kit = Kit::venue(db).await;
    let quote = quoted(&kit, THREE_TO_FIVE, Value::Null).await;
    let expected = amounts("700.00 625.00 0.00 75.00 700.00 625.00 0.00");
    assert_eq!(quote["amounts"], expected);
    let lines = json!([
        {"starts_at": "2027-03-03T07:00:00Z", "price": "300.00"},
        {"starts_at": "2027-03-03T08:00:00Z", "price": "400.00"},
    ]);
    assert_eq!(quote["lines"], lines);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_02_no_discount(db: PgPool) {
    let kit = Kit::venue(db).await;
    let quote = quoted(&kit, SEVEN, Value::Null).await;
    let expected = amounts("400.00 357.14 0.00 42.86 400.00 357.14 0.00");
    assert_eq!(quote["amounts"], expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_03_senior_citizen_or_pwd(db: PgPool) {
    let kit = Kit::venue(db).await;
    let expected = amounts("400.00 357.14 71.43 0.00 285.71 0.00 285.71");
    for kind in ["senior", "pwd"] {
        let quote = quoted(&kit, SEVEN, json!(kind)).await;
        assert_eq!(quote["amounts"], expected, "{kind}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_04_national_athlete_coach_or_medal_of_valor(db: PgPool) {
    let kit = Kit::venue(db).await;
    let expected = amounts("400.00 357.14 71.43 34.29 320.00 285.71 0.00");
    for kind in ["athlete", "valor"] {
        let quote = quoted(&kit, SEVEN, json!(kind)).await;
        assert_eq!(quote["amounts"], expected, "{kind}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_05_round_once_on_the_total(db: PgPool) {
    let kit = Kit::venue(db).await;
    let quote = quoted(&kit, SEVEN_TO_TEN, Value::Null).await;
    let expected = amounts("1200.00 1071.43 0.00 128.57 1200.00 1071.43 0.00");
    assert_eq!(quote["amounts"], expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_06_three_hours_for_a_senior(db: PgPool) {
    let kit = Kit::venue(db).await;
    let quote = quoted(&kit, SEVEN_TO_TEN, json!("senior")).await;
    let expected = amounts("1200.00 1071.43 214.29 0.00 857.14 0.00 857.14");
    assert_eq!(quote["amounts"], expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_07_two_prices_for_an_athlete(db: PgPool) {
    let kit = Kit::venue(db).await;
    let quote = quoted(&kit, THREE_TO_FIVE, json!("athlete")).await;
    let expected = amounts("700.00 625.00 125.00 60.00 560.00 500.00 0.00");
    assert_eq!(quote["amounts"], expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_08_weekend(db: PgPool) {
    let kit = Kit::venue(db).await;
    let saturday = quoted(&kit, &["2027-03-06 19:00"], Value::Null).await;
    let expected = amounts("450.00 401.79 0.00 48.21 450.00 401.79 0.00");
    assert_eq!(saturday["amounts"], expected);
    let friday = quoted(&kit, &["2027-03-05 19:00"], Value::Null).await;
    assert_eq!(friday["amounts"]["total"], "400.00");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_09_marked_holiday(db: PgPool) {
    let kit = Kit::venue(db).await;
    let holiday = &["2027-03-25 19:00"];
    let before = quoted(&kit, holiday, Value::Null).await;
    assert_eq!(before["amounts"]["total"], "400.00");
    sqlx::query("insert into marked_date (day) values ('2027-03-25')")
        .execute(&kit.admin)
        .await
        .expect("holiday");
    let marked = quoted(&kit, holiday, Value::Null).await;
    assert_eq!(marked["amounts"]["total"], "450.00");
}
