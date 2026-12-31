//! Security re-check of M1 after pull request 165. Attacks, never merged. Tests with "rest" in the name are expected to
//! be red: they show what the repair leaves open.

use std::sync::Arc;

use axum::http::StatusCode;
use futures_util::future::{join, join_all};
use serde_json::{Value, json};
use sqlx::PgPool;

use super::proofs::prove_from;
use super::{hold_from, link, player, refusal, with};
use crate::people::access::Limits;
use crate::testkit::{As, Kit};

const HOME: &str = "203.0.113.7";
/// Court hours that nobody else can book because of bookings without a decision.
const OPEN: &str = "select count(*) from court_hour h join booking b on b.id = h.booking_id
    where b.state in ('held', 'to_check')";

/// With the limits of the live site.
async fn live(db: PgPool) -> Kit {
    Kit::venue(db)
        .await
        .with(|app| app.limits = Arc::new(Limits::new(&app.clock, 1)))
}

/// Block number `n` of four hours: 20 on each day from 2 March on.
fn block_of_four(n: usize) -> (i32, Vec<String>) {
    let (day, n) = (2 + n / 20, n % 20);
    let first = 7 + n / 5 * 4;
    let hours = (first..first + 4).map(|hour| format!("2027-03-{day:02} {hour:02}:00"));
    (n as i32 % 5 + 1, hours.collect())
}

async fn take(
    kit: &Kit,
    address: &str,
    who: usize,
    block: usize,
    as_whom: Value,
) -> (StatusCode, Value) {
    let (court, hours) = block_of_four(block);
    let hours: Vec<&str> = hours.iter().map(String::as_str).collect();
    let form = with(player(kit, who, court, &hours), as_whom);
    hold_from(kit, address, &form).await
}

async fn jobs(kit: &Kit) {
    crate::bookings::sweep(&kit.app).await.expect("sweep");
    crate::public::forget_connections(&kit.app)
        .await
        .expect("forget");
}

fn minute(n: usize) -> String {
    format!("2027-03-01 {:02}:{:02}:00", 9 + n / 60, n % 60)
}

/// One connection for 100 minutes with the real limits. In turn it proves at once, and lets a hold run out and proves
/// late. The jobs run every minute, so the memory forgets what it may forget.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_one_connection_for_100_minutes(db: PgPool) {
    let kit = live(db).await;
    let (mut most, mut late, mut proven) = (0, Vec::new(), 0);
    for n in 0..100 {
        kit.at(&minute(n));
        jobs(&kit).await;
        let (status, answer) = take(&kit, HOME, n, n, json!({})).await;
        if status == StatusCode::OK {
            let link = link(&answer);
            if n % 2 == 0 {
                proven += usize::from(prove_from(&kit, &link, HOME).await.0 == StatusCode::OK);
            } else {
                late.push((n, link));
            }
        }
        for (_, link) in late.iter().filter(|(held, _)| held + 16 <= n) {
            proven += usize::from(prove_from(&kit, link, HOME).await.0 == StatusCode::OK);
        }
        most = most.max(kit.count(OPEN).await);
    }
    println!("most open hours: {most}, proofs that were taken: {proven}");
    assert!(proven > 3, "the attack did not run");
    assert!(most <= 24, "{most} court hours through one connection");
}

/// Twelve late proofs and six new holds of one connection at the same moment, three times.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_one_connection_many_at_the_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    for round in 0..3 {
        let (hour, first) = (9 + round, round * 20);
        let mut late = Vec::new();
        for batch in 0..2 {
            kit.at(&format!("2027-03-01 {hour:02}:{:02}:00", batch * 16));
            for n in batch * 6..batch * 6 + 6 {
                let (status, answer) = take(&kit, HOME, first + n, first + n, json!({})).await;
                assert_eq!(status, StatusCode::OK, "{answer}");
                late.push(link(&answer));
            }
        }
        kit.at(&format!("2027-03-01 {hour:02}:32:00"));
        jobs(&kit).await;
        assert_eq!(kit.count(OPEN).await, 0);
        let proofs = late.iter().map(|link| prove_from(&kit, link, HOME));
        let holds = (12..18).map(|n| take(&kit, HOME, first + n, first + n, json!({})));
        let (proofs, holds) = join(join_all(proofs), join_all(holds)).await;
        let said: Vec<_> = proofs.iter().chain(&holds).map(refusal).collect();
        let open = kit.count(OPEN).await;
        println!("round {round}: {open} open, {said:?}");
        assert!((1..=24).contains(&open), "{open} court hours");
        sqlx::raw_sql("update booking set state = 'rejected'; delete from court_hour")
            .execute(&kit.admin)
            .await
            .expect("Ben rejects all");
    }
}

/// Ana through eight connections: four late proofs and four new holds at the same moment, three times.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_one_person_many_connections_at_the_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    // The same person in every spelling that the app knows.
    let ana = |n: usize| {
        let emails = ["ana@example.com", "ANA@Example.com", " ana@example.com "];
        let mobiles = ["0917 123 4567", "+63 917 123 4567", "0917-123-4567"];
        json!({"email": emails[n % 3], "mobile": mobiles[n % 3]})
    };
    for round in 0..3 {
        let (hour, first) = (9 + round, round * 20);
        let mut late = Vec::new();
        for n in 0..4 {
            kit.at(&format!("2027-03-01 {hour:02}:{:02}:00", n / 2 * 16));
            let (status, answer) =
                take(&kit, &format!("198.51.100.{n}"), n, first + n, ana(n)).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            late.push(link(&answer));
        }
        kit.at(&format!("2027-03-01 {hour:02}:32:00"));
        let proofs = late.iter().enumerate().map(|(n, link)| {
            let kit = &kit;
            async move { prove_from(kit, link, &format!("198.51.100.{n}")).await }
        });
        let holds = (4..8).map(|n| {
            let (kit, who) = (&kit, ana(n));
            async move { take(kit, &format!("198.51.100.{n}"), n, first + n, who).await }
        });
        let (proofs, holds) = join(join_all(proofs), join_all(holds)).await;
        let said: Vec<_> = proofs.iter().chain(&holds).map(refusal).collect();
        let open = kit.count(OPEN).await;
        println!("round {round}: {open} open, {said:?}");
        assert!((1..=8).contains(&open), "{open} court hours");
        sqlx::raw_sql("update booking set state = 'rejected'; delete from court_hour")
            .execute(&kit.admin)
            .await
            .expect("Ben rejects all");
    }
}

/// Ben rejects a payment, the connection fills the gap, and Ben takes the rejection back.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rejected_and_taken_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    for n in 0..6 {
        let (_, answer) = take(&kit, HOME, n, n, json!({})).await;
        assert_eq!(
            prove_from(&kit, &link(&answer), HOME).await.0,
            StatusCode::OK
        );
    }
    kit.at("2027-03-01 10:00:00");
    jobs(&kit).await;
    let ben = kit.sign_in("Ben").await;
    let id: uuid::Uuid = sqlx::query_scalar(
        "select p.id from payment p join booking b on b.id = p.booking_id where b.name = 'Player 0'",
    )
    .fetch_one(&kit.admin)
    .await
    .expect("payment");
    let no = json!({"reason": "no_money", "note": null, "amount_arrived": "0.00"});
    let path = format!("/api/staff/payments/{id}/reject");
    let (status, answer) = kit.post(&path, &ben, no).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    jobs(&kit).await;
    let (_, answer) = take(&kit, HOME, 7, 7, json!({})).await;
    assert_eq!(
        prove_from(&kit, &link(&answer), HOME).await.0,
        StatusCode::OK
    );
    let path = format!("/api/staff/payments/{id}/take-back");
    let (status, answer) = kit.post(&path, &ben, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    jobs(&kit).await;
    println!("open after the clerk: {}", kit.count(OPEN).await);
    let more = take(&kit, HOME, 8, 8, json!({})).await;
    assert_eq!(refusal(&more), (429, "open_hours"));
    // Moving an unchecked booking away, so that a day is free again, is not possible at all.
    let code: String =
        sqlx::query_scalar("select code from booking where state = 'to_check' limit 1")
            .fetch_one(&kit.admin)
            .await
            .expect("code");
    let hours = [crate::testkit::manila("2027-03-09 19:00")];
    let place = json!({"court_id": 1, "hours": hours});
    let path = format!("/api/staff/bookings/{code}/move");
    let (status, answer) = kit.post(&path, &ben, place).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    println!("moving an unchecked booking: {}", answer["message"]);
}

/// How many court hours of 2 March go in 6 minutes, with six invented players for each address.
async fn through(kit: &Kit, addresses: &[&str]) -> i64 {
    for n in 0..6 {
        kit.at(&minute(n));
        for (place, address) in addresses.iter().enumerate() {
            let block = place * 6 + n;
            if block >= 20 {
                continue;
            }
            let (status, answer) = take(kit, address, block, block, json!({})).await;
            if status == StatusCode::OK {
                prove_from(kit, &link(&answer), address).await;
            }
        }
    }
    kit.count(OPEN).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_four_connections(db: PgPool) {
    let kit = live(db).await;
    let four = ["198.51.100.1", "198.51.100.2", "192.0.2.3", "192.0.2.4"];
    let gone = through(&kit, &four).await;
    assert!(
        gone <= 24,
        "{gone} of the 85 court hours of tomorrow are gone after 6 minutes"
    );
}

/// A line at home or a rented server often has a /56 or a /48, which is 256 or 65,536 networks of the size that counts
/// as one connection.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_one_ipv6_line(db: PgPool) {
    let kit = live(db).await;
    let four = [
        "2001:db8:1:1::1",
        "2001:db8:1:2::1",
        "2001:db8:1:3::1",
        "2001:db8:1:4::1",
    ];
    let gone = through(&kit, &four).await;
    assert!(
        gone <= 24,
        "{gone} of the 85 court hours of tomorrow are gone after 6 minutes, all from one /56"
    );
}

/// Somebody who knows Ana's email or number uses up her 8 hours. She has no way to book online until a clerk looks.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_a_stranger_uses_up_the_hours_of_ana(db: PgPool) {
    let kit = live(db).await;
    let ana = json!({"mobile": "0917 123 4567"});
    kit.at("2027-03-01 22:00:00");
    for n in 0..2 {
        let (_, answer) = take(&kit, HOME, n, n, ana.clone()).await;
        assert_eq!(
            prove_from(&kit, &link(&answer), HOME).await.0,
            StatusCode::OK
        );
    }
    kit.at("2027-03-02 06:00:00");
    jobs(&kit).await;
    let hers = hold_from(
        &kit,
        "198.51.100.9",
        &kit.ana(&["2027-03-04 19:00", "2027-03-04 20:00"]),
    )
    .await;
    assert_eq!(
        refusal(&hers),
        (200, "none"),
        "Ana, 8 hours later: {}",
        hers.1["message"]
    );
}

/// The same, and she has paid already. Her proof comes a minute late.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_ana_has_paid_and_cannot_send_her_proof(db: PgPool) {
    let kit = live(db).await;
    let (_, answer) = hold_from(
        &kit,
        "198.51.100.9",
        &kit.ana(&["2027-03-04 19:00", "2027-03-04 20:00"]),
    )
    .await;
    let hers = link(&answer);
    let ana = json!({"mobile": "0917 123 4567"});
    for (n, at) in ["2027-03-01 09:01:00", "2027-03-01 09:15:30"]
        .iter()
        .enumerate()
    {
        kit.at(at);
        let (status, answer) = take(&kit, HOME, n, n, ana.clone()).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        prove_from(&kit, &link(&answer), HOME).await;
    }
    kit.at("2027-03-01 09:16:00");
    let sent = prove_from(&kit, &hers, "198.51.100.9").await;
    assert_eq!(refusal(&sent), (200, "none"), "{}", sent.1["message"]);
}

/// Proofs whose hours are gone take no court hour, so no limit counts them. Each one is an entry on To settle and an
/// email to an address that the attacker chooses.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_late_proofs_fill_the_list_to_settle(db: PgPool) {
    let kit = live(db).await;
    let mut before: Vec<As> = Vec::new();
    let mut taken = 0;
    for round in 0..8 {
        kit.at(&minute(round * 16));
        jobs(&kit).await;
        let mut now = Vec::new();
        for n in 0..5 {
            let form = player(&kit, round * 5 + n, n as i32 + 1, &["2027-03-04 19:00"]);
            let (status, answer) = hold_from(&kit, HOME, &form).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            now.push(link(&answer));
        }
        for link in &before {
            let (status, answer) = prove_from(&kit, link, HOME).await;
            taken += usize::from(status == StatusCode::OK && answer["state"] == "no_court");
        }
        before = now;
    }
    let list = kit
        .count("select count(*) from to_settle where closed_at is null")
        .await;
    let emails = kit
        .count("select count(distinct to_address) from email")
        .await;
    assert!(
        list <= 24,
        "{list} entries on To settle and emails to {emails} strangers after 2 hours from one connection, {taken} proofs"
    );
}

/// The count of a connection is only in memory.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_m1_rest_a_restart_forgets_the_connection(db: PgPool) {
    let kit = Kit::venue(db).await;
    for n in 0..6 {
        let (_, answer) = take(&kit, HOME, n, n, json!({})).await;
        prove_from(&kit, &link(&answer), HOME).await;
    }
    let kit = kit.with(|app| app.players = Default::default());
    for n in 6..12 {
        let (status, answer) = take(&kit, HOME, n, n, json!({})).await;
        if status == StatusCode::OK {
            prove_from(&kit, &link(&answer), HOME).await;
        }
    }
    let open = kit.count(OPEN).await;
    assert!(
        open <= 24,
        "{open} court hours through one connection after a restart"
    );
}
