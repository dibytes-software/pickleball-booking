//! The To settle list: how money gets off it.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::money_back::{by_gcash, refund};
use super::{
    Proof, Waiting, approve, close_court, emails, entry, pay_difference, proof, reject, state,
    to_settle,
};
use crate::testkit::{As, Kit};

/// The path of the open entry of a booking, the largest if there are several.
async fn entry_path(kit: &Kit, w: &Waiting) -> String {
    let id = sqlx::query_scalar!(
        "select id from to_settle where booking_id = $1 and closed_at is null order by amount desc limit 1",
        w.booking
    )
    .fetch_one(&kit.admin)
    .await
    .expect("an open entry");
    format!("/api/staff/to-settle/{id}/close")
}

pub(super) async fn close(kit: &Kit, who: &As, w: &Waiting, how: &str) -> (StatusCode, Value) {
    let path = entry_path(kit, w).await;
    let body = json!({"how": how, "note": "Asked the player by phone"});
    kit.post(&path, who, body).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_22_an_entry_stays_until_someone_settles_it(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let leo = proof(
        &kit,
        Proof {
            name: "Leo",
            ..Default::default()
        },
    )
    .await;
    approve(&kit, &ben, &leo, "400.00").await;
    close_court(&kit, &ben, &leo, &["2027-03-03 19:00"]).await;
    kit.at("2027-03-10 18:00:00");
    let ben = kit.sign_in("Ben").await;
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&leo, "closed_court", "400.00")]);

    let path = entry_path(&kit, &leo).await;
    let (status, answer) = kit
        .post(&path, &ben, json!({"how": "other", "note": ""}))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(answer["fields"]["note"].is_string());
    assert_eq!(to_settle(&kit, &ben).await.len(), 1);

    // Leo has no court. A new time, a refund or "no money" ends that; other words would leave him like this for good.
    let (status, answer) = close(&kit, &ben, &leo, "other").await;
    let refused = (StatusCode::CONFLICT, &json!("not_possible"));
    assert_eq!((status, &answer["code"]), refused);
    assert_eq!(state(&kit, &leo).await, "no_court");
    assert_eq!(to_settle(&kit, &ben).await, list);

    // Mia has her court and paid too much.
    let more = Proof {
        name: "Mia",
        hours: &["2027-03-12 19:00"],
        number: "5555 5555",
        ..Default::default()
    };
    let mia = proof(&kit, more).await;
    approve(&kit, &ben, &mia, "500.00").await;
    let path = entry_path(&kit, &mia).await;
    let body = json!({"how": "other", "note": "Mia gives it to the junior team"});
    let key = Uuid::now_v7();
    for _ in 0..2 {
        let (status, _) = kit.send(Method::POST, &path, &ben, key, body.clone()).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(to_settle(&kit, &ben).await, list);
    let log = "select count(*) from activity_log where action = 'to_settle.closed' and who = 'Ben'
               and reason = 'Mia gives it to the junior team'";
    assert_eq!(kit.count(log).await, 1);
    let (status, answer) = kit.post(&path, &ben, body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["message"], "Already settled by Ben, 6:00 PM");
}

/// "No money had arrived" ends the booking as a rejected one. The invoice is cancelled, because nothing was sold.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_50_no_money_had_arrived(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let leo = proof(&kit, Proof::default()).await;
    approve(&kit, &ben, &leo, "400.00").await;
    close_court(&kit, &ben, &leo, &["2027-03-03 19:00"]).await;
    let (status, answer) = close(&kit, &ben, &leo, "no_money").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(state(&kit, &leo).await, "rejected");
    assert!(to_settle(&kit, &ben).await.is_empty());
    assert_eq!(kit.count("select count(*) from refund").await, 0);
    let payment =
        "select count(*) from payment where decision = 'rejected' and reject_reason = 'no_money'
                   and amount_arrived = 0";
    assert_eq!(kit.count(payment).await, 1);
    let memo = "select count(*) from sales_document where kind = 'credit_memo' and total = 400.00";
    assert_eq!(kit.count(memo).await, 1);
    assert_eq!(
        emails(&kit, &leo).await,
        ["yours", "closed_court", "not_accepted"]
    );
}

/// The transfer never came, but the cash at the door did. That money stays on the list.
#[sqlx::test(migrations = "../../migrations")]
async fn no_money_forgets_only_the_payment_that_never_came(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let senior = Proof {
        name: "Ramon",
        kind: Some(rules::DiscountKind::Senior),
        ..Default::default()
    };
    let ramon = proof(&kit, senior).await;
    approve(&kit, &ben, &ramon, "285.71").await;
    pay_difference(&kit, &ramon).await;
    close_court(&kit, &ben, &ramon, &["2027-03-03 19:00"]).await;
    let (status, answer) = close(&kit, &ben, &ramon, "no_money").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(state(&kit, &ramon).await, "rejected");
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ramon, "wrong_amount", "114.29")]);
}

/// Rain takes the whole booking of a senior who paid the difference at the door. "No money" about that difference says
/// nothing about the transfer, which did arrive.
#[sqlx::test(migrations = "../../migrations")]
async fn no_money_about_the_difference_does_not_reject_the_booking(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let senior = Proof {
        name: "Ramon",
        kind: Some(rules::DiscountKind::Senior),
        sent_at: "2027-03-01 09:00",
        ..Default::default()
    };
    let ramon = proof(&kit, senior).await;
    approve(&kit, &ben, &ramon, "285.71").await;
    pay_difference(&kit, &ramon).await;
    close_court(&kit, &ben, &ramon, &["2027-03-03 19:00"]).await;
    let before = to_settle(&kit, &ben).await;
    assert_eq!(before.len(), 2);

    let (_, open) = kit.get("/api/staff/to-settle", &ben).await;
    let mut rows = open["rows"].as_array().expect("rows").iter();
    let difference = rows.find(|row| row["amount"] == "114.29").expect("entry");
    assert_eq!(difference["method"], "cash");
    assert_eq!(difference["purpose"], "difference");
    let id = difference["id"].as_str().expect("id");
    let path = format!("/api/staff/to-settle/{id}/close");
    let body = json!({"how": "no_money", "note": "Nothing in the drawer"});
    let (status, answer) = kit.post(&path, &ben, body).await;
    let refused = (StatusCode::CONFLICT, &json!("not_possible"));
    assert_eq!((status, &answer["code"]), refused);
    assert_eq!(state(&kit, &ramon).await, "no_court");
    assert_eq!(to_settle(&kit, &ben).await, before);

    // The difference goes back, and then the transfer turns out to be the one that never came.
    let (status, answer) = refund(&kit, &ben, &ramon, by_gcash("114.29")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (status, answer) = close(&kit, &ben, &ramon, "no_money").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(state(&kit, &ramon).await, "rejected");
    assert!(to_settle(&kit, &ben).await.is_empty());
}

/// A late payment whose court is gone waits for a new time or a refund. "Other" would leave it like that for good.
#[sqlx::test(migrations = "../../migrations")]
async fn a_late_payment_without_a_court_is_not_closed_with_other(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    reject(&kit, &ben, &ana, "no_money", "0.00").await;
    kit.at("2027-03-03 19:00:00");
    let ben = kit.sign_in("Ben").await;
    let back = super::step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(back.0, StatusCode::OK, "{}", back.1);
    let list = [entry(&ana, "slot_gone", "400.00")];
    assert_eq!(to_settle(&kit, &ben).await, list);
    let (status, answer) = close(&kit, &ben, &ana, "other").await;
    let refused = (StatusCode::CONFLICT, &json!("not_possible"));
    assert_eq!((status, &answer["code"]), refused);
    let words = answer["message"].as_str().expect("words");
    assert!(
        words.contains("new time") && words.contains("refund"),
        "{words}"
    );
    assert_eq!(state(&kit, &ana).await, "no_court");
    assert_eq!(to_settle(&kit, &ben).await, list);
}

/// An extra amount or a wrong amount that never came only corrects what arrived. The booking stays as it is.
#[sqlx::test(migrations = "../../migrations")]
async fn an_amount_that_was_typed_too_high_is_corrected(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    approve(&kit, &ben, &ana, "500.00").await;
    let (status, answer) = close(&kit, &ben, &ana, "no_money").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(state(&kit, &ana).await, "confirmed");
    let arrived = "select count(*) from payment where amount_arrived = 400.00";
    assert_eq!(kit.count(arrived).await, 1);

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
    reject(&kit, &ben, &leo, "wrong_amount", "300.00").await;
    assert_eq!(
        close(&kit, &ben, &leo, "no_money").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(state(&kit, &leo).await, "rejected");
    assert_eq!(
        kit.count("select count(*) from payment where amount_arrived = 0")
            .await,
        1
    );
}

/// One of two hours is gone, the other is still hers: "no money" would undo the approval, and that is the owner's.
#[sqlx::test(migrations = "../../migrations")]
async fn a_booking_that_still_has_a_court_is_not_rejected_from_the_list(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let two_hours = Proof {
        hours: &["2027-03-03 19:00", "2027-03-03 20:00"],
        ..Default::default()
    };
    let ana = proof(&kit, two_hours).await;
    approve(&kit, &ben, &ana, "800.00").await;
    close_court(&kit, &ben, &ana, &["2027-03-03 20:00"]).await;
    let (status, answer) = close(&kit, &ben, &ana, "no_money").await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("not_possible"))
    );
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&ana, "closed_court", "400.00")]);
}

/// A payment to check that lost one of its hours: rejecting and taking back leave the list as it was.
#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_hour_stays_on_the_list_when_a_rejection_is_taken_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let two_hours = Proof {
        hours: &["2027-03-03 19:00", "2027-03-03 20:00"],
        ..Default::default()
    };
    let ana = proof(&kit, two_hours).await;
    close_court(&kit, &ben, &ana, &["2027-03-03 20:00"]).await;
    let before = [entry(&ana, "closed_court", "400.00")];
    assert_eq!(to_settle(&kit, &ben).await, before);
    reject(&kit, &ben, &ana, "used_before", "800.00").await;
    let all = [entry(&ana, "wrong_amount", "800.00")];
    assert_eq!(to_settle(&kit, &ben).await, all);
    let back = super::step(&kit, &ben, &ana, "take-back", Value::Null).await;
    assert_eq!(back.0, StatusCode::OK, "{}", back.1);
    assert_eq!(to_settle(&kit, &ben).await, before);
    assert_eq!(state(&kit, &ana).await, "to_check");
}

#[sqlx::test(migrations = "../../migrations")]
async fn to_settle_comes_in_pages_of_fifty(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    for _ in 0..51 {
        let now = kit.app.clock.now();
        let mut db = kit.admin.acquire().await.expect("connection");
        super::super::settle::add(
            &mut db,
            now,
            ana.booking,
            ana.payment,
            "extra_amount",
            1.into(),
        )
        .await
        .expect("entry");
    }
    let (_, first) = kit.get("/api/staff/to-settle", &ben).await;
    assert_eq!(first["rows"].as_array().expect("rows").len(), 50);
    let next = first["next"].as_str().expect("more");
    let (_, second) = kit
        .get(&format!("/api/staff/to-settle?after={next}"), &ben)
        .await;
    assert_eq!(second["rows"].as_array().expect("rows").len(), 1);
    assert_eq!(second["next"], Value::Null);
}
