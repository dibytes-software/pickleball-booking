//! A request that waits for another one is decided and dated when its turn comes, not when it was sent.

use std::time::Duration;

use axum::http::StatusCode;
use futures_util::future::join;
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};

use super::settle::close;
use super::{Proof, Waiting, approve, close_court, proof, reject, state, step};
use crate::bookings;
use crate::testkit::Kit;

/// Another request that is not done yet holds this booking.
async fn held(kit: &Kit, w: &Waiting) -> Transaction<'static, Postgres> {
    let mut other = kit.admin.begin().await.expect("begin");
    sqlx::query_scalar!("select id from booking where id = $1 for update", w.booking)
        .fetch_one(&mut *other)
        .await
        .expect("lock");
    other
}

/// Returns as soon as a request waits for a lock.
async fn somebody_waits(kit: &Kit) {
    let waiting = "select count(*) from pg_stat_activity
                   where datname = current_database() and wait_event_type = 'Lock'";
    for _ in 0..1000 {
        if kit.count(waiting).await > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("nobody waits for the lock");
}

/// The clock goes on while a request waits, and then the other one lets go.
async fn let_go_at(kit: &Kit, other: Transaction<'static, Postgres>, later: &str) {
    somebody_waits(kit).await;
    kit.at(later);
    other.commit().await.expect("let go");
}

/// A proof of the last evening of January, for an hour in February.
async fn in_january(kit: &Kit, name: &str, court: i32, number: &str) -> Waiting {
    let sent = Proof {
        name,
        court,
        number,
        hours: &["2027-02-10 19:00"],
        sent_at: "2027-01-31 23:10",
        ..Default::default()
    };
    proof(kit, sent).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_40_an_approval_that_waits_over_midnight(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-01-31 23:30:00");
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let ana = in_january(&kit, "Ana", 1, "1234567890123").await;
    let other = held(&kit, &ana).await;
    kit.at("2027-01-31 23:59:59");
    let approval = approve(&kit, &ben, &ana, "400.00");
    let midnight = let_go_at(&kit, other, "2027-02-01 00:00:01");
    let ((status, answer), ()) = join(approval, midnight).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let february = "select count(*) from sales_document d join payment p on p.booking_id = d.booking_id
                    where d.number = 42 and d.issued_on = '2027-02-01' and p.decided_at = d.issued_at";
    assert_eq!(kit.count(february).await, 1);
}

/// Leo's approval takes its number first, a moment after midnight. Ana's has read the clock before midnight and gets
/// the next number.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_40_a_higher_number_never_has_an_earlier_date(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-01-31 23:30:00");
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let ana = in_january(&kit, "Ana", 1, "1234567890123").await;
    let leo = in_january(&kit, "Leo", 2, "5555 5555").await;
    let mut other = kit.admin.begin().await.expect("begin");
    sqlx::query("select from number_series for update")
        .execute(&mut *other)
        .await
        .expect("lock");
    kit.at("2027-01-31 23:59:59");
    let midnight = async {
        somebody_waits(&kit).await;
        kit.at("2027-02-01 00:00:01");
        let now = kit.app.clock.now();
        sqlx::query!(
            "update payment set decision = 'approved', decided_at = $2, amount_arrived = amount_due where id = $1",
            leo.payment,
            now.to_sqlx()
        )
        .execute(&mut *other)
        .await
        .expect("decision");
        let first = bookings::confirm(&mut other, now, leo.booking).await;
        assert_eq!(first.expect("confirm").number, Some(42));
        other.commit().await.expect("let go");
    };
    let ((status, answer), ()) = join(approve(&kit, &ben, &ana, "400.00"), midnight).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let february =
        "select count(*) from sales_document where number in (42, 43) and issued_on = '2027-02-01'";
    assert_eq!(kit.count(february).await, 2);
}

/// The clock was a day ahead for one approval. That date can never be changed, and no other paper takes it over.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_40_a_clock_that_jumped_ahead_dates_only_one_paper(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-01-31 23:30:00");
    kit.permit(41).await;
    let ana = in_january(&kit, "Ana", 1, "1234567890123").await;
    let leo = in_january(&kit, "Leo", 2, "5555 5555").await;
    for (moment, w) in [("2027-02-02 12:00:00", &leo), ("2027-02-01 12:00:00", &ana)] {
        kit.at(moment);
        let ben = kit.sign_in("Ben").await;
        let (status, answer) = approve(&kit, &ben, w, "400.00").await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    let days = "select count(*) from sales_document
                where (number, issued_on) in ((42, '2027-02-02'), (43, '2027-02-01'))";
    assert_eq!(kit.count(days).await, 2);
}

/// Taken back a second before play, but its turn comes after play has started: the court is gone (GV-17).
#[sqlx::test(migrations = "../../migrations")]
async fn a_rejection_is_not_taken_back_into_a_game_that_has_started(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(&kit, Proof::default()).await;
    reject(&kit, &ben, &ana, "no_money", "0.00").await;
    let other = held(&kit, &ana).await;
    kit.at("2027-03-03 18:59:59");
    let back = step(&kit, &ben, &ana, "take-back", Value::Null);
    let play = let_go_at(&kit, other, "2027-03-03 19:00:01");
    let ((status, answer), ()) = join(back, play).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(state(&kit, &ana).await, "no_court");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_entry_that_waits_over_midnight_is_closed_on_the_new_day(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-01-31 23:30:00");
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let leo = in_january(&kit, "Leo", 1, "1234567890123").await;
    approve(&kit, &ben, &leo, "400.00").await;
    close_court(&kit, &ben, &leo, &["2027-02-10 19:00"]).await;
    let other = held(&kit, &leo).await;
    kit.at("2027-01-31 23:59:59");
    let closing = close(&kit, &ben, &leo, "no_money");
    let midnight = let_go_at(&kit, other, "2027-02-01 00:00:01");
    let ((status, answer), ()) = join(closing, midnight).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let february = "select count(*) from sales_document d join to_settle s on s.booking_id = d.booking_id
                    where d.kind = 'credit_memo' and d.issued_on = '2027-02-01' and s.closed_at = d.issued_at";
    assert_eq!(kit.count(february).await, 1);
}
