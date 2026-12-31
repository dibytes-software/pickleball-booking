//! Approve, reject, take back, correct a number: GV-31 to GV-37 and what belongs to them.

use std::io::Cursor;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::future::join;
use image::{ImageFormat, Rgb, RgbImage, imageops};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Proof, approve, emails, entry, proof, record, reject, state, step, to_settle};
use crate::testkit::{As, Kit};

#[sqlx::test(migrations = "../../migrations")]
async fn gv_31_exact_amount(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let (status, answer) = approve(&kit, &ben, &ana, "400.00").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["state"], "confirmed");
    assert_eq!(answer["decision"]["what"], "approved");
    assert_eq!(answer["decision"]["by"], "Ben");
    assert_eq!(answer["decision"]["at"], "2027-03-02T09:12:00Z");
    let invoice = "select count(*) from sales_document where kind = 'invoice' and number = 42 and total = 400.00";
    assert_eq!(kit.count(invoice).await, 1);
    let second = "select count(*) from email where kind = 'yours' and document_id is not null";
    assert_eq!(kit.count(second).await, 1);
    let log = "select count(*) from activity_log where action = 'payment.approved' and who = 'Ben'";
    assert_eq!(kit.count(log).await, 1);
    assert!(to_settle(&kit, &ben).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_32_too_little(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let (status, answer) = approve(&kit, &ben, &ana, "300.00").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "too_little");
    assert_eq!(state(&kit, &ana).await, "to_check");
    assert_eq!(kit.count("select count(*) from sales_document").await, 0);

    let (status, answer) = reject(&kit, &ben, &ana, "wrong_amount", "300.00").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["state"], "rejected");
    assert_eq!(kit.count("select count(*) from court_hour").await, 0);
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "wrong_amount", "300.00")]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_33_too_much(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(0).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let (status, answer) = approve(&kit, &ben, &ana, "500.00").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(state(&kit, &ana).await, "confirmed");
    let invoice = "select count(*) from sales_document where kind = 'invoice' and total = 400.00";
    assert_eq!(kit.count(invoice).await, 1);
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "extra_amount", "100.00")]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_34_reused_reference_number(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let earlier = proof(
        &kit,
        Proof {
            name: "Leo",
            hours: &["2026-12-03 19:00"],
            sent_at: "2026-12-03 12:00",
            number: "1234 567 890123",
            ..Default::default()
        },
    )
    .await;
    let again = proof(
        &kit,
        Proof {
            number: "1234567890123",
            ..Default::default()
        },
    )
    .await;
    let new = proof(
        &kit,
        Proof {
            name: "Mia",
            court: 3,
            number: "9083 164 275510",
            ..Default::default()
        },
    )
    .await;
    assert_eq!(record(&kit, &ben, &new).await["used_before"], json!([]));
    let warning = json!([{"what": "number", "code": earlier.code, "day": "2026-12-03"}]);
    assert_eq!(record(&kit, &ben, &again).await["used_before"], warning);

    let (status, answer) = approve(&kit, &ben, &again, "400.00").await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::BAD_REQUEST, &json!("reason_needed"))
    );
    assert_eq!(state(&kit, &again).await, "to_check");

    let body =
        json!({"amount_arrived": "400.00", "reuse_reason": "Two transfers, checked in GCash"});
    let (status, answer) = step(&kit, &ben, &again, "approve", body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let log = "select count(*) from activity_log where action = 'payment.approved'
               and reason = 'Two transfers, checked in GCash'";
    assert_eq!(kit.count(log).await, 1);
}

/// A made-up receipt: the same wallet and layout each time, only the bars for the digits differ.
pub(super) fn receipt(number: &str) -> RgbImage {
    let mut sheet = RgbImage::from_fn(1170, 2532, |_, y| {
        Rgb(if y < 400 { [20, 90, 220] } else { [255; 3] })
    });
    for (place, digit) in (0u32..).zip(number.bytes()) {
        for bar in (0..4u32).filter(|bar| digit >> bar & 1 == 1) {
            let (left, top) = (100 + place * 70, 1200 + bar * 60);
            for (x, y) in (0..50).flat_map(|x| (0..40).map(move |y| (x, y))) {
                sheet.put_pixel(left + x, top + y, Rgb([30, 40, 60]));
            }
        }
    }
    sheet
}

pub(super) fn file(sheet: &RgbImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    sheet.write_to(&mut bytes, format).expect("picture");
    bytes.into_inner()
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_35_reused_picture(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let first = receipt("1234567890123");
    let half = imageops::resize(&first, 585, 1266, imageops::FilterType::Lanczos3);
    let send = async |name: &str, court: i32, number: &str, picture: Vec<u8>| {
        let sent = Proof {
            name,
            court,
            number,
            picture: Some(picture),
            ..Default::default()
        };
        proof(&kit, sent).await
    };
    let ana = send("Ana", 1, "1111 1111", file(&first, ImageFormat::Png)).await;
    let other = file(&receipt("9083164275510"), ImageFormat::Png);
    let mia = send("Mia", 2, "2222 2222", other).await;
    assert_eq!(record(&kit, &ben, &mia).await["used_before"], json!([]));

    let same = send("Leo", 3, "3333 3333", file(&first, ImageFormat::Png)).await;
    let warning = json!([{"what": "picture", "code": ana.code, "day": "2027-03-02"}]);
    assert_eq!(record(&kit, &ben, &same).await["used_before"], warning);
    let (_, answer) = approve(&kit, &ben, &same, "400.00").await;
    assert_eq!(answer["code"], "reason_needed");

    let smaller = send("Ramon", 4, "4444 4444", file(&half, ImageFormat::Jpeg)).await;
    let seen = record(&kit, &ben, &smaller).await;
    let codes: Vec<_> = seen["used_before"]
        .as_array()
        .expect("list")
        .iter()
        .map(|used| used["code"].as_str().expect("code"))
        .collect();
    assert_eq!(codes, [&ana.code, &same.code]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_36_two_clerks(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    let ana = proof(&kit, Proof::default()).await;
    assert_eq!(approve(&kit, &ben, &ana, "400.00").await.0, StatusCode::OK);
    kit.at("2027-03-02 17:12:01");
    let (status, answer) = reject(&kit, &mia, &ana, "no_money", "0.00").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "decided");
    assert_eq!(answer["message"], "Already approved by Ben, 5:12 PM");
    assert_eq!(answer["data"]["decision"]["by"], "Ben");
    assert_eq!(state(&kit, &ana).await, "confirmed");
    assert_eq!(kit.count("select count(*) from sales_document").await, 1);
    assert_eq!(emails(&kit, &ana).await, ["yours"]);
}

/// Two clerks in the same moment, many rounds: two approvals, or an approval and a rejection.
#[sqlx::test(migrations = "../../migrations")]
async fn data_no_lost_update_of_two_decisions_at_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    let mut approved = 0;
    for round in 0..30 {
        let (day, hour) = (3 + round / 15, 7 + round % 15);
        let hours = [&*format!("2027-03-{day:02} {hour:02}:00")];
        let sent = Proof {
            hours: &hours,
            number: &format!("7000 {round:04}"),
            ..Default::default()
        };
        let w = proof(&kit, sent).await;
        let due = record(&kit, &ben, &w).await["amount_due"].clone();
        let due = due.as_str().expect("amount");
        let first = approve(&kit, &ben, &w, due);
        let (one, two) = match round % 2 {
            0 => join(first, approve(&kit, &mia, &w, due)).await,
            _ => join(first, reject(&kit, &mia, &w, "no_money", "0.00")).await,
        };
        let mut both = [one.0, two.0];
        both.sort();
        assert_eq!(
            both,
            [StatusCode::OK, StatusCode::CONFLICT],
            "round {round}"
        );
        assert_eq!(emails(&kit, &w).await.len(), 1, "round {round}");
        approved += i64::from(state(&kit, &w).await == "confirmed");
    }
    assert_eq!(
        kit.count("select count(*) from sales_document").await,
        approved
    );
    // No number is missing and none is there twice.
    let last = kit
        .count("select max(number)::bigint from sales_document")
        .await;
    assert_eq!(last, 41 + approved);
}

/// Leo held the hour after the rejection and never paid. Nobody has cleared his hold away yet.
#[sqlx::test(migrations = "../../migrations")]
async fn a_hold_that_ran_out_does_not_keep_the_hour_from_a_rejection_taken_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    reject(&kit, &ben, &ana, "no_money", "0.00").await;
    let mut form = kit.ana(&["2027-03-03 19:00"]);
    form["name"] = json!("Leo");
    form["email"] = json!("leo@example.com");
    let (status, answer) = kit.post("/api/bookings", &As::Player, form).await;
    assert!(status.is_success(), "{answer}");
    kit.at("2027-03-02 17:27:30");
    let leo = "select count(*) from booking b join court_hour h on h.booking_id = b.id where b.state = 'held'";
    assert_eq!(kit.count(leo).await, 1, "his hold is still in its place");
    let (status, answer) = step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(state(&kit, &ana).await, "to_check");
    assert!(to_settle(&kit, &ben).await.is_empty());
    assert_eq!(kit.count(leo).await, 0);
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_37_reject_and_take_it_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let before = record(&kit, &ben, &ana).await;
    let (status, answer) = reject(&kit, &ben, &ana, "no_money", "0.00").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(kit.count("select count(*) from court_hour").await, 0);
    assert!(to_settle(&kit, &ben).await.is_empty());
    let told =
        "select count(*) from email where kind = 'not_accepted' and data->>'reason' = 'no_money'";
    assert_eq!(kit.count(told).await, 1);

    let (status, answer) = step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, before, "as if nothing had happened");
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);

    reject(&kit, &ben, &ana, "no_money", "0.00").await;
    let leo = proof(
        &kit,
        Proof {
            name: "Leo",
            number: "5555 5555",
            ..Default::default()
        },
    )
    .await;
    let (status, answer) = step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(state(&kit, &ana).await, "no_court");
    assert_eq!(state(&kit, &leo).await, "to_check");
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "slot_gone", "400.00")]);
    let mails = ["not_accepted", "checking", "not_accepted", "checking"];
    assert_eq!(emails(&kit, &ana).await, mails);
    let words =
        "select count(*) from email where kind = 'checking' and data->>'why' = 'taken_back'";
    assert_eq!(kit.count(words).await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_16_a_mistyped_number_is_corrected(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let sent = Proof {
        number: "1234 567 890124",
        picture: Some(file(&receipt("1234567890123"), ImageFormat::Png)),
        ..Default::default()
    };
    let ana = proof(&kit, sent).await;
    let seen = record(&kit, &ben, &ana).await;
    assert_eq!(seen["amount_due"], "400.00");
    assert_eq!(seen["method"], "gcash");
    assert_eq!(seen["account"]["account_number"], "0917 000 0001");
    assert_eq!(seen["has_picture"], true);
    let path = format!("/api/staff/payments/{}/picture", ana.payment);
    let request = kit
        .request(Method::GET, &path, &ben, Uuid::now_v7())
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, picture) = kit.raw(request).await;
    assert_eq!(status, StatusCode::OK);
    assert!(image::guess_format(&picture).is_ok());

    let body = json!({"reference_number": "1234 567 890123"});
    let (status, answer) = step(&kit, &ben, &ana, "reference", body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(approve(&kit, &ben, &ana, "400.00").await.0, StatusCode::OK);
    let number = record(&kit, &ben, &ana).await["reference_number"].clone();
    assert_eq!(number, "1234 567 890123");
    let history = "select count(*) from activity_log where action = 'payment.reference_corrected'
                   and old_value->>'reference_number' = '1234 567 890124'";
    assert_eq!(kit.count(history).await, 1);

    let body = json!({"reference_number": "12"});
    let (status, answer) = step(&kit, &ben, &ana, "reference", body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(answer["fields"]["reference_number"].is_string());
}

/// The number on one earlier booking and the picture on another: the warning names both.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_17_warnings_name_booking_and_date(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let picture = file(&receipt("1234567890123"), ImageFormat::Png);
    let leo = Proof {
        name: "Leo",
        court: 1,
        hours: &["2026-12-03 19:00"],
        sent_at: "2026-12-03 12:00",
        ..Default::default()
    };
    let leo = proof(&kit, leo).await;
    let mia = Proof {
        name: "Mia",
        court: 1,
        number: "7777 7777",
        sent_at: "2027-03-01 08:00",
        picture: Some(picture.clone()),
        ..Default::default()
    };
    let mia = proof(&kit, mia).await;
    // A rejected payment counts too.
    reject(&kit, &ben, &mia, "no_money", "0.00").await;
    let ana = Proof {
        picture: Some(picture),
        ..Default::default()
    };
    let ana = proof(&kit, ana).await;
    let used = record(&kit, &ben, &ana).await["used_before"].clone();
    let both = json!([
        {"what": "number", "code": leo.code, "day": "2026-12-03"},
        {"what": "picture", "code": mia.code, "day": "2027-03-01"},
    ]);
    assert_eq!(used, both);
    let short = json!({"amount_arrived": "400.00", "reuse_reason": "ok"});
    let (_, answer) = step(&kit, &ben, &ana, "approve", short).await;
    assert!(answer["fields"]["reuse_reason"].is_string());
    let body = json!({"amount_arrived": "400.00", "reuse_reason": "Seen twice in the wallet"});
    let (status, answer) = step(&kit, &ben, &ana, "approve", body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["decision"]["note"], "Seen twice in the wallet");
}

/// Money that arrived stands on the list exactly once, whichever way a rejection goes.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_19_no_peso_is_lost_or_listed_twice(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let other = json!({"reason": "other", "amount_arrived": "0.00"});
    let (status, answer) = step(&kit, &ben, &ana, "reject", other).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(answer["fields"]["note"].is_string());
    let (_, answer) = reject(&kit, &ben, &ana, "no_money", "400.00").await;
    assert!(answer["fields"]["amount_arrived"].is_string());

    reject(&kit, &ben, &ana, "wrong_amount", "300.00").await;
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "wrong_amount", "300.00")]);
    step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(state(&kit, &ana).await, "to_check");
    assert!(to_settle(&kit, &ben).await.is_empty());

    reject(&kit, &ben, &ana, "wrong_amount", "300.00").await;
    kit.at("2027-03-03 19:00:00");
    step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(state(&kit, &ana).await, "no_court", "play has started");
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "slot_gone", "300.00")]);
    let (status, answer) = step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("decided"))
    );
    let (status, _) = approve(&kit, &ben, &ana, "400.00").await;
    assert_eq!(status, StatusCode::CONFLICT, "its court is gone");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_20_the_other_clerk_sees_who_decided(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    let ana = proof(&kit, Proof::default()).await;
    reject(&kit, &mia, &ana, "number_not_found", "0.00").await;
    for (path, body) in [
        ("approve", json!({"amount_arrived": "400.00"})),
        (
            "reject",
            json!({"reason": "no_money", "amount_arrived": "0.00"}),
        ),
        ("reference", json!({"reference_number": "1234 5678"})),
    ] {
        let (status, answer) = step(&kit, &ben, &ana, path, body).await;
        assert_eq!(status, StatusCode::CONFLICT, "{path}");
        assert_eq!(answer["message"], "Already rejected by Mia, 5:12 PM");
        assert_eq!(answer["data"]["id"], json!(ana.payment));
    }
    assert_eq!(emails(&kit, &ana).await, ["not_accepted"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_approve_without_money(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let leo = proof(
        &kit,
        Proof {
            name: "Leo",
            court: 1,
            ..Default::default()
        },
    )
    .await;
    let ana = proof(&kit, Proof::default()).await;
    // Nobody signed in, and a player with a link.
    for who in [As::Player, As::Link(format!("{}.x", ana.code))] {
        let (status, _) = approve(&kit, &who, &ana, "400.00").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    // What the page sends about price and state is not believed.
    let body = json!({"amount_arrived": "1.00", "amount_due": "1.00", "state": "confirmed"});
    let (_, answer) = step(&kit, &ben, &ana, "approve", body).await;
    assert_eq!(answer["code"], "too_little");
    let (status, answer) = approve(&kit, &ben, &ana, "400.00").await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::BAD_REQUEST, &json!("reason_needed"))
    );
    for w in [&leo, &ana] {
        assert_eq!(state(&kit, w).await, "to_check");
    }
    let body = json!({"amount_arrived": "400.00", "reuse_reason": "Same number, two transfers"});
    assert_eq!(
        step(&kit, &ben, &ana, "approve", body).await.0,
        StatusCode::OK
    );
    let log = "select count(*) from activity_log where action = 'payment.approved' and who = 'Ben'
               and staff_id is not null and reason = 'Same number, two transfers'";
    assert_eq!(kit.count(log).await, 1);
}

/// Every decision pressed twice in the same moment: one effect, the same answer.
#[sqlx::test(migrations = "../../migrations")]
async fn data_idempotent_retry_of_every_decision(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let twice = async |path: &str, body: Value| {
        let path = format!("/api/staff/payments/{}/{path}", ana.payment);
        let key = Uuid::now_v7();
        let send = || kit.send(Method::POST, &path, &ben, key, body.clone());
        let (one, two) = join(send(), send()).await;
        assert_eq!(one, two, "{path}");
        assert_eq!(one.0, StatusCode::OK, "{path} {}", one.1);
        assert_eq!(send().await, one, "{path} once more");
    };
    twice("reference", json!({"reference_number": "4321 0001"})).await;
    twice(
        "reject",
        json!({"reason": "wrong_amount", "amount_arrived": "300.00"}),
    )
    .await;
    assert_eq!(to_settle(&kit, &ben).await.len(), 1);
    twice("take-back", Value::Null).await;
    twice("approve", json!({"amount_arrived": "500.00"})).await;
    assert_eq!(to_settle(&kit, &ben).await.len(), 1);
    assert_eq!(
        emails(&kit, &ana).await,
        ["not_accepted", "checking", "yours"]
    );
    assert_eq!(kit.count("select count(*) from sales_document").await, 1);
    assert_eq!(kit.count("select count(*) from activity_log").await, 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_paper_number_typed_with_the_approval_counts_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    let leo = proof(
        &kit,
        Proof {
            name: "Leo",
            court: 1,
            number: "5555 5555",
            ..Default::default()
        },
    )
    .await;
    assert_eq!(record(&kit, &ben, &ana).await["paper_invoice"], true);
    let body = json!({"amount_arrived": "400.00", "paper_number": "000123"});
    let (status, answer) = step(&kit, &ben, &ana, "approve", body.clone()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (status, answer) = step(&kit, &ben, &leo, "approve", body).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("number_used"))
    );
    assert_eq!(state(&kit, &leo).await, "to_check");
    assert_eq!(approve(&kit, &ben, &leo, "400.00").await.0, StatusCode::OK);
    let missing = "select count(*) from booking where paper_needed and paper_number is null";
    assert_eq!(kit.count(missing).await, 1);
}

/// Approved, reversed and approved with another number on paper: the log keeps the first one.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_55_a_second_paper_number_is_logged_with_the_first(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let ana = proof(&kit, Proof::default()).await;
    let approval = |paper: &str| json!({"amount_arrived": "400.00", "paper_number": paper});
    let (status, answer) = step(&kit, &ben, &ana, "approve", approval("000123")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let path = format!("/api/staff/bookings/{}/reverse", ana.code);
    let why = json!({"reason": "Wrong payment"});
    let (status, answer) = kit.post(&path, &carla, why).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (status, answer) = step(&kit, &ben, &ana, "approve", approval("000125")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let first = "select count(*) from activity_log where action = 'payment.approved'
        and old_value->>'paper_number' = '000123' and new_value->>'paper_number' = '000125'";
    assert_eq!(kit.count(first).await, 1);
}

/// Ben is signed in, and another website sends his approval of a real payment, complete with his cookie.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_other_website(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let ana = proof(&kit, Proof::default()).await;
    let leo = Proof {
        name: "Leo",
        court: 3,
        number: "9876 543 210987",
        ..Proof::default()
    };
    let leo = proof(&kit, leo).await;
    let ben = kit.sign_in("Ben").await;
    let As::Staff(token) = &ben else {
        panic!("a session")
    };
    let send = async |path: &str, origin: Option<&str>, site: Option<&str>| {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::COOKIE, format!("{}={token}", crate::auth::COOKIE))
            .header(header::CONTENT_TYPE, "application/json")
            .header("idempotency-key", Uuid::now_v7().to_string());
        for (name, value) in [("origin", origin), ("sec-fetch-site", site)] {
            if let Some(value) = value {
                request = request.header(name, value);
            }
        }
        let body = json!({"amount_arrived": "400.00"}).to_string();
        let (status, body) = kit
            .raw(request.body(Body::from(body)).expect("request"))
            .await;
        (status, String::from_utf8_lossy(&body).into_owned())
    };
    let ours = Some("https://courts.example");
    let approval = |id: Uuid| format!("/api/staff/payments/{id}/approve");
    for (origin, site) in [
        (Some("https://evil.example"), Some("cross-site")),
        (Some("https://evil.example"), None),
        (Some("https://other.courts.example"), Some("same-site")),
        (Some("http://courts.example"), None),
        (Some("null"), Some("cross-site")),
        (ours, Some("cross-site")),
        (None, Some("same-origin")),
        (None, None),
    ] {
        for path in [approval(ana.payment).as_str(), "/api/staff/sign-out"] {
            let (status, body) = send(path, origin, site).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{origin:?} {site:?} {path}");
            assert!(body.contains("did not come from our own page"), "{body}");
        }
        assert_eq!(state(&kit, &ana).await, "to_check", "{origin:?} {site:?}");
    }
    let changed = "select (select count(*) from payment where decision is not null)
        + (select count(*) from activity_log) + (select count(*) from email)";
    assert_eq!(kit.count(changed).await, 0);
    // The very same request from our own page works. Older browsers do not say which kind of site it was.
    for (waiting, site) in [(&ana, Some("same-origin")), (&leo, None)] {
        let (status, body) = send(&approval(waiting.payment), ours, site).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(state(&kit, waiting).await, "confirmed");
    }
}
