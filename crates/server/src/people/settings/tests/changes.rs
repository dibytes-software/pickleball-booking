//! Courts, hours, prices, marked dates, payment accounts and pictures.

use axum::http::{Method, StatusCode};
use rules::Money;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{add_picture, booked, change, day_of_prices, details, png, texts, with_code};
use crate::testkit::{As, Kit, manila};

const PRICES: &str = "/api/staff/settings/prices";
const DATES: &str = "/api/staff/settings/marked-dates";
const HOURS: &str = "/api/staff/settings/opening-hours";
const COURTS: &str = "/api/staff/settings/courts";
const ACCOUNTS: &str = "/api/staff/settings/accounts";

async fn put(kit: &Kit, who: &As, path: &str, body: Value) -> (StatusCode, Value) {
    kit.send(Method::PUT, path, who, Uuid::now_v7(), body).await
}

/// The price the server works out for an hour.
async fn price(kit: &Kit, hour: &str) -> Option<Money> {
    let mut db = kit.app.db.acquire().await.expect("connection");
    let list = crate::venue::prices(&mut db).await.expect("prices");
    list.price(manila(hour))
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_9_a_marked_holiday_has_the_weekend_price(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let hour = "2027-03-25 19:00";
    assert_eq!(price(&kit, hour).await, Some(Money::from(400)));

    let marked = json!([{"day": "2027-03-25", "note": "Maundy Thursday"}]);
    let settings = change(&kit, &carla, Method::PUT, DATES, json!({"dates": marked})).await;
    assert_eq!(settings["marked_dates"], marked);
    assert_eq!(price(&kit, hour).await, Some(Money::from(450)));

    change(&kit, &carla, Method::PUT, DATES, json!({"dates": []})).await;
    assert_eq!(price(&kit, hour).await, Some(Money::from(400)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn marked_dates_are_checked_and_past_ones_stay(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let one = |day: &str| json!({"day": day, "note": ""});
    for (dates, sentence) in [
        (
            json!([one("2027-02-28")]),
            "Sun 28 Feb 2027 is over. Choose a day from today on.",
        ),
        (
            json!([one("2027-03-25"), one("2027-03-25")]),
            "Thu 25 Mar 2027 is there twice.",
        ),
    ] {
        let (status, refused) = put(&kit, &carla, DATES, json!({"dates": dates})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["fields"]["dates"], sentence);
    }
    let today = json!({"dates": [one("2027-03-01")]});
    change(&kit, &carla, Method::PUT, DATES, today).await;

    kit.at("2027-03-02 09:00");
    let carla = kit.sign_in("Carla").await;
    let settings = change(&kit, &carla, Method::PUT, DATES, json!({"dates": []})).await;
    assert_eq!(settings["marked_dates"], json!([]));
    assert_eq!(kit.count("select count(*) from marked_date").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_10_a_new_price_does_not_touch_a_hold(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let ana = booked(&kit, "Ana", 2, "2027-03-03 19:00", "held").await;
    assert_eq!(ana.total, Money::from(400));

    let new =
        json!({"weekday": day_of_prices("500", 6, 23), "weekend": day_of_prices("450", 6, 23)});
    let settings = change(&kit, &carla, Method::PUT, PRICES, new).await;
    assert_eq!(settings["prices"]["weekday"][19], "500.00");

    let totals = "select total::text from booking order by id";
    assert_eq!(texts(&kit, totals).await, ["400.00"]);
    let leo = booked(&kit, "Leo", 2, "2027-03-03 20:00", "held").await;
    assert_eq!(leo.total, Money::from(500));
    let lines = "select price::text from booking_line order by starts_at";
    assert_eq!(texts(&kit, lines).await, ["400.00", "500.00"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_45_every_open_hour_keeps_a_price(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let weekend = day_of_prices("450", 6, 23);

    let mut typed = day_of_prices("400", 6, 23);
    typed[7] = json!("0.50");
    typed[19] = json!("400,00");
    let body = json!({"weekday": typed, "weekend": weekend});
    let (status, refused) = put(&kit, &carla, PRICES, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused["fields"],
        json!({"weekday": "7 AM, 7 PM: Type a price from ₱1.00 to ₱100,000.00"})
    );

    let body = json!({"weekday": day_of_prices("400", 6, 22), "weekend": weekend});
    let (status, refused) = put(&kit, &carla, PRICES, body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["code"], "setup_missing");
    assert_eq!(refused["data"], json!(["prices"]));
    assert_eq!(
        refused["message"],
        "These open hours would have no price: weekday 10 PM. Set their price first."
    );

    // The same from the other side: an earlier opening needs a price first.
    let day = |weekday: i32| json!({"weekday": weekday, "opens": 5, "closes": 23});
    let (status, refused) = put(&kit, &carla, HOURS, json!({"days": [day(6)]})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        refused["message"],
        "These open hours would have no price: weekend 5 AM. Set their price first."
    );
    assert_eq!(kit.count("select count(*) from price").await, 34);
    assert_eq!(kit.count("select count(*) from opening_hours").await, 7);
    assert_eq!(kit.count("select count(*) from activity_log").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_44_a_court_with_coming_bookings_stays_on(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 12:00");
    let carla = kit.sign_in("Carla").await;
    let ana = booked(&kit, "Ana", 3, "2027-03-03 19:00", "confirmed").await;
    booked(&kit, "Leo", 4, "2027-03-03 19:00", "held").await;
    let off = |name: &str| json!({"name": name, "active": false});
    let (three, four) = (format!("{COURTS}/3"), format!("{COURTS}/4"));

    let (status, refused) = put(&kit, &carla, &three, off("Court 3")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["code"], "has_bookings");
    assert_eq!(
        refused["message"],
        "Court 3 has 1 coming booking. Move it first, then switch the court off."
    );
    assert_eq!(refused["data"][0]["code"], json!(ana.code));
    assert_eq!(refused["data"][0]["slot"]["court"], "Court 3");
    // A hold counts for its 15 minutes.
    let (status, _) = put(&kit, &carla, &four, off("Court 4")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    kit.at("2027-03-02 12:15");
    let settings = change(&kit, &carla, Method::PUT, &four, off("Court 4")).await;
    assert_eq!(settings["courts"][3]["active"], false);

    // Until the last hour is played.
    for (moment, expected) in [
        ("2027-03-03 19:59", StatusCode::CONFLICT),
        ("2027-03-03 20:00", StatusCode::OK),
    ] {
        kit.at(moment);
        let carla = kit.sign_in("Carla").await;
        let (status, _) = put(&kit, &carla, &three, off("Court 3")).await;
        assert_eq!(status, expected, "{moment}");
    }
}

/// A player takes any court, and court 1 is closed for good after the list of courts was read.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_44_a_court_that_is_closed_at_the_same_moment_is_not_booked(db: PgPool) {
    let kit = Kit::venue(db).await;
    let mut form = kit.ana(&["2027-03-03 21:00"]);
    form["court_id"] = json!(1);
    let (status, held) = kit.post("/api/bookings", &As::Player, form.clone()).await;
    assert_eq!(status, StatusCode::OK, "{held}");
    // Court 1 is taken, so the next one goes to court 2, and that is being closed as `put_court` does it.
    form["court_id"] = Value::Null;
    let mut closing = kit.admin.begin().await.expect("begin");
    for step in [
        "select from court where id = 2 for update",
        "update court set active = false where id = 2",
    ] {
        sqlx::query(step).execute(&mut *closing).await.expect(step);
    }
    let waits = "select count(*) from pg_stat_activity
                 where datname = current_database() and wait_event_type = 'Lock'";
    let closed = async {
        while kit.count(waits).await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        closing.commit().await.expect("closed");
    };
    let ((status, held), ()) = tokio::join!(kit.post("/api/bookings", &As::Player, form), closed);
    assert_eq!(status, StatusCode::OK, "{held}");
    assert_eq!(held["booking"]["slot"]["court_id"], 3);
    assert_eq!(
        kit.count("select count(*) from court_hour where court_id = 2")
            .await,
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_44_shorter_hours_do_not_touch_bookings(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    booked(&kit, "Ana", 3, "2027-03-03 21:00", "confirmed").await;
    let days: Vec<Value> = (1..=6)
        .map(|day| json!({"weekday": day, "opens": 8, "closes": 20}))
        .collect();
    let settings = change(&kit, &carla, Method::PUT, HOURS, json!({"days": days})).await;
    assert_eq!(settings["opening_hours"], json!(days));
    let states = "select state from booking b join court_hour h on h.booking_id = b.id";
    assert_eq!(texts(&kit, states).await, ["confirmed"]);

    for (day, sentence) in [
        (
            json!({"weekday": 7, "opens": 20, "closes": 20}),
            "Sunday has to close after it opens, at midnight at the latest.",
        ),
        (days[0].clone(), "Monday is there twice."),
        (
            json!({"weekday": 8, "opens": 8, "closes": 20}),
            "A week has 7 days, from Monday to Sunday.",
        ),
    ] {
        let body = json!({"days": [days[0], day]});
        let (status, refused) = put(&kit, &carla, HOURS, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["fields"]["days"], sentence);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn courts_are_named_once_and_one_stays_on(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let (status, refused) = kit
        .post(COURTS, &carla, json!({"name": "Court 1", "active": true}))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(refused["fields"]["name"], "Another court has this name");
    let missing = json!({"name": "Court 9", "active": true});
    let (status, _) = put(&kit, &carla, &format!("{COURTS}/99"), missing).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for court in 1..=4 {
        let body = json!({"name": format!("Court {court}"), "active": false});
        change(
            &kit,
            &carla,
            Method::PUT,
            &format!("{COURTS}/{court}"),
            body,
        )
        .await;
    }
    let last = json!({"name": "Court 5", "active": false});
    let (status, refused) = put(&kit, &carla, &format!("{COURTS}/5"), last).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        refused["message"],
        "At least one court has to stay switched on."
    );
}

fn gcash(number: &str, active: bool) -> Value {
    json!({"method": "gcash", "bank_name": null, "account_name": "Test Courts Inc.", "account_number": number,
        "qr_picture_id": null, "active": active})
}

/// Whoever can change where players pay could take every payment.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_payment_account_only_the_owner_with_a_fresh_code(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let path = format!("{ACCOUNTS}/1");
    let new = gcash("0917 000 0009", true);
    for (who, code) in [(&ben, "not_allowed"), (&carla, "code_needed")] {
        let (status, refused) = put(&kit, who, &path, new.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(refused["code"], code);
        let (status, _) = kit.post(ACCOUNTS, who, new.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let numbers = "select account_number from payment_account order by id";
    let before = ["0917 000 0001", "0917 000 0002", "0000 1111 22"];
    assert_eq!(texts(&kit, numbers).await, before);
    assert_eq!(kit.count("select count(*) from email").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_46_a_change_needs_a_code_and_is_told_to_every_owner(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let path = format!("{ACCOUNTS}/1");
    let new = gcash("0917 000 0009", true);
    let (status, refused) = put(&kit, &carla, &path, new.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(refused["code"], "code_needed");
    for _ in 0..2 {
        // The second time nothing is different, so nobody hears about it.
        let (status, settings) = with_code(&kit, &carla, Method::PUT, &path, new.clone()).await;
        assert_eq!(status, StatusCode::OK, "{settings}");
        assert_eq!(settings["accounts"][0]["account_number"], "0917 000 0009");
    }
    let letters =
        "select to_address || ': ' || (data->>'what') from email where kind = 'account_changed'";
    assert_eq!(
        texts(&kit, letters).await,
        [
            "carla@example.com: Carla changed an account. Before: GCash, Test Courts Inc., 0917 000 0001. \
          Now: GCash, Test Courts Inc., 0917 000 0009."
        ]
    );
    let log = "select (old_value->>'account_number') || ' ' || (new_value->>'account_number') from activity_log";
    assert_eq!(texts(&kit, log).await, ["0917 000 0001 0917 000 0009"]);

    let bank = json!({"method": "bank", "bank_name": "", "account_name": "T", "account_number": "12 <b>",
        "qr_picture_id": null, "active": true});
    let (status, refused) = with_code(&kit, &carla, Method::POST, ACCOUNTS, bank).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let wrong = refused["fields"].as_object().expect("fields");
    let wrong: Vec<_> = wrong.keys().map(String::as_str).collect();
    assert_eq!(wrong, ["account_name", "account_number", "bank_name"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_payment_account_stays_on(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    sqlx::query("update payment_account set active = false where id > 1")
        .execute(&kit.admin)
        .await
        .expect("switched off");
    let off = gcash("0917 000 0001", false);
    let path = format!("{ACCOUNTS}/1");
    let (status, refused) = with_code(&kit, &carla, Method::PUT, &path, off).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["data"], json!(["accounts"]));
    assert_eq!(
        refused["message"],
        "Players need an account to pay to. Add another one before you switch this one off."
    );
    assert_eq!(kit.count("select count(*) from email").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn manage_core_records_with_old_and_new_value_in_the_log(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;

    // Sent twice, added once.
    let once = Uuid::now_v7();
    let court = json!({"name": "Court 6", "active": true});
    for _ in 0..2 {
        let (status, settings) = kit
            .send(Method::POST, COURTS, &carla, once, court.clone())
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(settings["courts"][5]["name"], "Court 6");
        assert_eq!(settings["courts"].as_array().map(Vec::len), Some(6));
    }
    let renamed = json!({"name": "Center Court", "active": true});
    let first = format!("{COURTS}/1");
    let settings = change(&kit, &carla, Method::PUT, &first, renamed.clone()).await;
    assert_eq!(settings["courts"][0]["name"], "Center Court");
    // Nothing is different this time, so the log stays as it is.
    change(&kit, &carla, Method::PUT, &first, renamed).await;

    let mut weekday = day_of_prices("300", 6, 23);
    for price in &mut weekday[16..23] {
        *price = json!("400.00");
    }
    weekday[22] = json!("350");
    let prices = json!({"weekday": weekday, "weekend": day_of_prices("450", 6, 23)});
    change(&kit, &carla, Method::PUT, PRICES, prices).await;
    let maya = json!({"method": "maya", "bank_name": null, "account_name": "Test Courts Inc.",
        "account_number": "0917 000 0004", "qr_picture_id": null, "active": true});
    let (status, _) = with_code(&kit, &carla, Method::POST, ACCOUNTS, maya).await;
    assert_eq!(status, StatusCode::OK);
    let mut venue = details(json!("00000000-0000-7000-8000-000000000001"));
    venue["trade_name"] = json!("Smash Test Courts");
    venue["email"] = json!("door@example.com");
    venue["photo_id"] = json!("00000000-0000-7000-8000-000000000001");
    let path = "/api/staff/settings/venue";
    let (status, _) = with_code(&kit, &carla, Method::PUT, path, venue).await;
    assert_eq!(status, StatusCode::OK);

    let (_, log) = kit.get("/api/staff/log", &carla).await;
    let rows = log["rows"].as_array().expect("rows");
    let sentences: Vec<_> = rows.iter().filter_map(|r| r["sentence"].as_str()).collect();
    assert_eq!(
        sentences,
        [
            "Venue changed: public email from desk@example.com to door@example.com, \
             trade name from Test Courts to Smash Test Courts",
            "Account added: account name Test Courts Inc., account number 0917 000 0004, switched on, method Maya",
            "Price changed: weekday 10 PM from ₱400.00 to ₱350.00",
            "Court changed: court Center Court, name from Court 1 to Center Court",
            "Court added: switched on, name Court 6",
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn venue_details_are_checked_field_by_field(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let path = "/api/staff/settings/venue";
    let certificate = json!("00000000-0000-7000-8000-000000000001");
    let mut bad = details(certificate.clone());
    for (field, value) in [
        ("trade_name", "T"),
        ("tin", "123-456-789-00000"),
        ("branch_code", "1"),
        ("phone", "call me"),
        ("email", "desk@"),
        ("how_to_complain", ""),
    ] {
        bad[field] = json!(value);
    }
    let (status, refused) = with_code(&kit, &carla, Method::PUT, path, bad).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let wrong = refused["fields"].as_object().expect("fields");
    let wrong: Vec<_> = wrong.keys().map(String::as_str).collect();
    let fields = [
        "branch_code",
        "email",
        "how_to_complain",
        "phone",
        "tin",
        "trade_name",
    ];
    assert_eq!(wrong, fields);

    let unknown = details(json!(Uuid::now_v7()));
    let (_, refused) = with_code(&kit, &carla, Method::PUT, path, unknown).await;
    assert_eq!(
        refused["fields"]["certificate_picture_id"],
        "This picture is not there. Please upload it again"
    );
    // The public page has to show the certificate, so an open venue keeps one.
    let without = details(Value::Null);
    let (status, refused) = with_code(&kit, &carla, Method::PUT, path, without).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["data"], json!(["certificate"]));
    let (status, _) = with_code(&kit, &carla, Method::PUT, path, details(certificate)).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn pictures_are_made_anew_and_fit_their_use(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let big = png(2400, 1600);
    for (picture_use, largest) in [("photo", 100), ("account", 100), ("certificate", 200)] {
        let (status, new) = add_picture(&kit, &carla, picture_use, &big).await;
        assert_eq!(status, StatusCode::OK, "{new}");
        let id: Uuid = new["id"].as_str().expect("id").parse().expect("id");
        let (mime, bytes): (String, i32) =
            sqlx::query_as("select mime, octet_length(bytes) from picture where id = $1")
                .bind(id)
                .fetch_one(&kit.admin)
                .await
                .expect("picture");
        assert_eq!(mime, "image/jpeg");
        assert!(bytes <= largest * 1024, "{picture_use}: {bytes} bytes");
    }

    let (status, refused) = add_picture(&kit, &carla, "photo", b"<svg onload=x>").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused["fields"]["picture"],
        "This is not a JPG, PNG or WebP picture. Send one of these."
    );
    let too_big = vec![0xff; 11 * 1024 * 1024];
    let (status, refused) = add_picture(&kit, &carla, "photo", &too_big).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused["fields"]["picture"],
        "This file is larger than 10 MB. Send a smaller picture."
    );
    let (status, refused) = add_picture(&kit, &carla, "avatar", &png(20, 20)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused["fields"],
        json!({"use": "Choose photo, certificate or account"})
    );
    // These wait in the same line as the proofs of players.
    let places = crate::public::picture_line::ORDINARY.try_acquire_many(4);
    let places = places.expect("all places");
    let (status, refused) = add_picture(&kit, &carla, "photo", &big).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused["code"], "busy");
    drop(places);
    let (status, _) = add_picture(&kit, &ben, "photo", &big).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(kit.count("select count(*) from picture").await, 4);
}
