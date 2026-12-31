//! The first day, the log page, and forgetting a person.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    add_picture, booked, change, day_of_prices, details, first_day, png, texts, with_code,
};
use crate::activity::{self, By, Entry};
use crate::people::settings::{SetupStep, clean_up, setup_missing};
use crate::testkit::{As, Kit, manila};

/// Booking stays closed, and the answer names this step first.
async fn is_missing(kit: &Kit, carla: &As, step: &str, words: &str) {
    let (status, refused) = kit
        .post("/api/staff/setup/finish", carla, Value::Null)
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{step}");
    assert_eq!(refused["code"], "setup_missing");
    assert_eq!(refused["data"][0], step);
    let message = refused["message"].as_str().expect("a sentence");
    let start = format!("Booking stays closed. Still missing: {words}");
    assert!(message.starts_with(&start), "{message}");
    let (_, settings) = kit.get("/api/staff/settings", carla).await;
    assert_eq!(settings["open"], false);
    assert_eq!(settings["setup_missing"], refused["data"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_43_booking_opens_when_no_step_is_missing(db: PgPool) {
    let (kit, carla) = first_day(db).await;
    let to = |what: &str| format!("/api/staff/settings/{what}");
    let (put, post) = (Method::PUT, Method::POST);

    is_missing(&kit, &carla, "venue", "venue and tax details").await;
    let settings = change(
        &kit,
        &carla,
        put.clone(),
        &to("venue"),
        details(Value::Null),
    )
    .await;
    assert_eq!(settings["venue"]["tin"], "123456789");

    is_missing(&kit, &carla, "certificate", "BIR certificate").await;
    let (_, picture) = add_picture(&kit, &carla, "certificate", &png(600, 800)).await;
    let with_picture = details(picture["id"].clone());
    change(&kit, &carla, put.clone(), &to("venue"), with_picture).await;

    is_missing(&kit, &carla, "courts", "courts").await;
    let court = json!({"name": "Court 1", "active": true});
    change(&kit, &carla, post.clone(), &to("courts"), court).await;

    is_missing(&kit, &carla, "opening_hours", "opening hours").await;
    let days = json!({"days": [{"weekday": 3, "opens": 19, "closes": 21}]});
    change(&kit, &carla, put.clone(), &to("opening-hours"), days).await;

    is_missing(&kit, &carla, "prices", "prices").await;
    // A marked date needs the weekend price, although the venue is closed on weekends.
    let dates = json!({"dates": [{"day": "2027-03-24", "note": "Town fiesta"}]});
    change(&kit, &carla, put.clone(), &to("marked-dates"), dates).await;
    let weekdays =
        json!({"weekday": day_of_prices("400", 19, 21), "weekend": vec![Value::Null; 24]});
    change(&kit, &carla, put.clone(), &to("prices"), weekdays).await;
    is_missing(&kit, &carla, "prices", "prices").await;
    // When that date is over, it asks for nothing any more.
    let mut db = kit.app.db.acquire().await.expect("connection");
    let steps = setup_missing(&mut db, manila("2027-03-25 10:00")).await;
    assert!(!steps.expect("steps").contains(&SetupStep::Prices));
    drop(db);
    let both =
        json!({"weekday": day_of_prices("400", 19, 21), "weekend": day_of_prices("450", 19, 21)});
    change(&kit, &carla, put, &to("prices"), both).await;

    is_missing(&kit, &carla, "accounts", "payment accounts").await;
    let account = json!({"method": "gcash", "bank_name": null, "account_name": "Test Courts Inc.",
        "account_number": "0917 000 0001", "qr_picture_id": null, "active": true});
    change(&kit, &carla, post.clone(), &to("accounts"), account).await;

    is_missing(&kit, &carla, "staff", "staff").await;
    sqlx::query(
        "insert into staff (name, email, email_key, role, created_at)
         values ('Ben', 'ben@example.com', 'ben@example.com', 'clerk', '2027-03-01T00:00:00Z')",
    )
    .execute(&kit.admin)
    .await
    .expect("clerk");

    for _ in 0..2 {
        // Opening it again changes nothing.
        let settings = change(
            &kit,
            &carla,
            post.clone(),
            "/api/staff/setup/finish",
            Value::Null,
        )
        .await;
        assert_eq!(settings["open"], true);
        assert_eq!(settings["setup_missing"], json!([]));
    }
    let opened = "select count(*) from activity_log where action = 'booking.opened'";
    assert_eq!(kit.count(opened).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_55_the_log_page_shows_every_entry_and_changes_none(db: PgPool) {
    let kit = Kit::venue(db).await;
    let mut tx = kit.app.db.begin().await.expect("begin");
    for number in 1..=51 {
        let entry = Entry {
            by: By::System,
            action: "test.done",
            booking: None,
            old: None,
            new: Some(json!({"number": number})),
            reason: None,
        };
        activity::write(&mut tx, kit.app.clock.now(), entry)
            .await
            .expect("entry");
    }
    tx.commit().await.expect("commit");
    kit.at("2027-03-02 08:00");
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let court = json!({"name": "Court 6", "active": true});
    change(
        &kit,
        &carla,
        Method::POST,
        "/api/staff/settings/courts",
        court,
    )
    .await;

    let (_, page) = kit.get("/api/staff/log", &carla).await;
    assert_eq!(page["rows"].as_array().map(Vec::len), Some(50));
    let newest = &page["rows"][0];
    assert_eq!(newest["who"], "Carla");
    assert_eq!(newest["at"], "2027-03-02T00:00:00Z");
    assert_eq!(newest["sentence"], "Court added: switched on, name Court 6");
    assert_eq!(page["rows"][1]["sentence"], "Test done: number 51");
    let next = format!(
        "/api/staff/log?after={}",
        page["next"].as_str().expect("more")
    );
    let (_, page) = kit.get(&next, &carla).await;
    assert_eq!(page["rows"].as_array().map(Vec::len), Some(2));
    assert_eq!(page["rows"][1]["sentence"], "Test done: number 1");
    assert_eq!(page["next"], Value::Null);

    for (filter, first, rows) in [
        ("from=2027-03-02&to=", "court.added", 1),
        ("to=2027-03-01", "test.done", 50),
        ("from=2027-03-03", "", 0),
        ("who=Carla", "court.added", 1),
        ("action=court", "court.added", 1),
        ("action=court.added", "court.added", 1),
        ("action=cou", "", 0),
    ] {
        let (status, page) = kit.get(&format!("/api/staff/log?{filter}"), &carla).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            page["rows"].as_array().map(Vec::len),
            Some(rows),
            "{filter}"
        );
        assert_eq!(page["rows"][0]["action"].as_str().unwrap_or(""), first);
    }
    for day in ["yesterday", "-005000-01-01"] {
        let path = format!("/api/staff/log?from={day}");
        let (status, refused) = kit.get(&path, &carla).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["fields"]["from"], "Choose a day");
    }
    let (status, _) = kit.get("/api/staff/log", &ben).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    for sql in [
        "update activity_log set who = 'Ben'",
        "delete from activity_log",
    ] {
        assert!(sqlx::query(sql).execute(&kit.app.db).await.is_err());
    }
    assert_eq!(kit.count("select count(*) from activity_log").await, 52);
}

/// Tables in which something still names Ana's address or number.
const TRACES: &str = r"select t.table_name::text from information_schema.tables t
    where t.table_schema = 'public' and t.table_type = 'BASE TABLE'
      and query_to_xml(format('select * from public.%I', t.table_name), true, false, '')::text
        ~* 'ana@example\.com|917 ?123 ?4567'
    order by 1";

#[sqlx::test(migrations = "../../migrations")]
async fn data_erasure_complete_after_a_request_to_be_forgotten(db: PgPool) {
    let kit = Kit::venue(db).await;
    let sold = booked(&kit, "Ana", 1, "2027-03-03 19:00", "confirmed").await;
    booked(&kit, "Ana", 2, "2027-03-03 19:00", "rejected").await;
    booked(&kit, "Leo", 3, "2027-03-03 19:00", "confirmed").await;
    let carla = kit.sign_in("Carla").await;
    // Leo's booking had her address first. It was corrected before his email went out.
    sqlx::query(
        "update email e set to_address = 'ana@example.com' from booking b where b.id = e.booking_id and b.name = 'Leo'",
    )
    .execute(&kit.admin)
    .await
    .expect("her address");

    // A saved answer shows her too.
    let record = format!("/api/staff/bookings/{}", sold.code);
    let (_, record) = kit.get(&record, &carla).await;
    sqlx::query("insert into request (key, what, answer, created_at) values ($1, '\\x00', $2, $3)")
        .bind(uuid::Uuid::now_v7())
        .bind(&record)
        .bind(jiff_sqlx::ToSqlx::to_sqlx(kit.app.clock.now()))
        .execute(&kit.admin)
        .await
        .expect("saved answer");
    assert_eq!(texts(&kit, TRACES).await, ["booking", "email", "request"]);

    let ana = json!({"email": " ANA@example.com "});
    let path = "/api/staff/privacy/delete";
    let (status, deleted) = with_code(&kit, &carla, Method::POST, path, ana).await;
    assert_eq!(status, StatusCode::OK, "{deleted}");
    assert_eq!(
        deleted["cleared"],
        json!({"bookings": 2, "pictures": 2, "emails": 2})
    );
    assert_eq!(texts(&kit, TRACES).await, Vec::<String>::new());
    let waiting = "select to_address from email where state = 'waiting'";
    assert_eq!(texts(&kit, waiting).await, ["leo@example.com"]);
    let names = "select name || ' ' || state from booking order by court_id";
    assert_eq!(
        texts(&kit, names).await,
        ["Ana confirmed", "Name deleted rejected", "Leo confirmed"]
    );
    // Her private links are over, Leo has everything he had.
    let whole = "select b.name from booking b join payment p on p.booking_id = b.id join screenshot s on s.payment_id = p.id
                 where b.link_secret is not null and b.email is not null and b.mobile is not null";
    assert_eq!(texts(&kit, whole).await, ["Leo"]);
    let marks =
        "select count(*) from payment where file_hash is not null and reference_key is not null";
    assert_eq!(kit.count(marks).await, 3);
    assert_eq!(kit.count("select count(*) from sales_document").await, 2);
}

/// Somebody still has to decide about this money or give it back, and needs to know to whom.
#[sqlx::test(migrations = "../../migrations")]
async fn a_name_stays_while_money_is_open(db: PgPool) {
    let kit = Kit::venue(db).await;
    for (court, state) in [
        (1, "rejected"),
        (2, "rejected"),
        (3, "held"),
        (4, "rejected"),
    ] {
        booked(&kit, "Ana", court, "2027-03-03 19:00", state).await;
    }
    sqlx::raw_sql(
        "insert into to_settle (id, booking_id, payment_id, why, amount, created_at)
           select gen_random_uuid(), b.id, p.id, 'wrong_amount', 300, p.sent_at
           from payment p join booking b on b.id = p.booking_id where b.court_id = 1;
         update booking set discount_kind = 'senior', discount_id_number = 'made-up 1' where court_id = 2;
         update booking set state = 'to_check' where court_id = 3;
         update booking set company_name = 'Ana Trading', company_address = '1 Sample Street', company_tin = '123456789'
           where court_id = 4;",
    )
    .execute(&kit.admin)
    .await
    .expect("rows");
    let carla = kit.sign_in("Carla").await;
    let ana = json!({"email": "ana@example.com"});
    let path = "/api/staff/privacy/delete";
    let (status, deleted) = with_code(&kit, &carla, Method::POST, path, ana).await;
    assert_eq!(status, StatusCode::OK, "{deleted}");
    assert_eq!(
        deleted["stays"][0],
        "The name on 2 bookings whose payment is not settled yet."
    );
    let names = "select name from booking order by court_id";
    let gone = "Name deleted";
    assert_eq!(texts(&kit, names).await, ["Ana", gone, "Ana", gone]);
    let more = "select count(*) from booking
        where num_nonnulls(company_name, company_address, company_tin, discount_id_number) > 0";
    assert_eq!(kit.count(more).await, 0);

    // A rejection without a name cannot be taken back: nobody is left for a court or an invoice.
    let payment = "select p.id::text from payment p join booking b on b.id = p.booking_id where b.court_id = 2";
    let payment = &texts(&kit, payment).await[0];
    let path = format!("/api/staff/payments/{payment}/take-back");
    let (status, refused) = kit.post(&path, &carla, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(refused["code"], "not_possible");

    // The nightly clean-up waits for the same thing.
    kit.at("2027-12-15 03:00");
    clean_up(&kit.app).await.expect("clean-up");
    assert_eq!(texts(&kit, names).await, ["Ana", gone, "Ana", gone]);
    sqlx::query("update to_settle set closed_at = '2027-12-15T10:00:00+08', closed_how = 'refund'")
        .execute(&kit.admin)
        .await
        .expect("settled");
    kit.at("2027-12-16 03:00");
    clean_up(&kit.app).await.expect("clean-up");
    assert_eq!(texts(&kit, names).await, [gone, gone, "Ana", gone]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_60_the_owner_sees_what_is_stored_and_deletes_it(db: PgPool) {
    let kit = Kit::venue(db).await;
    booked(&kit, "Ana", 1, "2027-03-03 19:00", "confirmed").await;
    booked(&kit, "Ana", 2, "2027-03-03 19:00", "rejected").await;
    let carla = kit.sign_in("Carla").await;
    let ana = json!({"mobile": "+63 917 123 4567"});
    let path = "/api/staff/privacy/delete";
    let (status, refused) = kit.post(path, &carla, ana.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(refused["code"], "code_needed");

    let (status, found) = kit
        .post("/api/staff/privacy/find", &carla, ana.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["bookings"].as_array().map(Vec::len), Some(2));
    assert_eq!(found["pictures"], 2);
    assert_eq!(found["emails"], 1);

    let (status, deleted) = with_code(&kit, &carla, Method::POST, path, ana.clone()).await;
    assert_eq!(status, StatusCode::OK, "{deleted}");
    assert_eq!(
        deleted["stays"][0],
        "The name on 1 paid booking, with invoices and receipts, until 31 December 2037. The tax rules ask for it."
    );

    let private = "select count(*) from booking where email is not null or mobile is not null
        or link_secret is not null";
    assert_eq!(kit.count(private).await, 0);
    assert_eq!(kit.count("select count(*) from screenshot").await, 0);
    let invoice = "select buyer_name from sales_document";
    assert_eq!(texts(&kit, invoice).await, ["Ana"]);

    let (_, found) = kit.post("/api/staff/privacy/find", &carla, ana).await;
    assert_eq!(
        found,
        json!({"bookings": [], "pictures": 0, "emails": 0, "stays": []})
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_owner_finds_a_person(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let path = "/api/staff/privacy/find";
    let (status, _) = kit
        .post(path, &ben, json!({"email": "ana@example.com"}))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    for (typed, field, sentence) in [
        (
            json!({}),
            "email",
            "Type an email address or a mobile number",
        ),
        (
            json!({"email": "ana@"}),
            "email",
            rules::input::email("ana@").expect_err("wrong"),
        ),
        (
            json!({"email": "ana@example.com", "mobile": "12"}),
            "mobile",
            rules::input::mobile("12").expect_err("wrong"),
        ),
    ] {
        let (status, refused) = kit.post(path, &carla, typed).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["fields"], json!({ field: sentence }));
    }
}
