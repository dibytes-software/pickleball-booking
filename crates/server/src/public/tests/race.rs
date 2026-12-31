//! Many people at the same moment: 64 requests for one court hour, 100 rounds, in four parts that run side by side.

use std::ops::Range;

use axum::http::StatusCode;
use futures_util::FutureExt;
use futures_util::future::join_all;
use jiff::SignedDuration;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::proofs::prove;
use super::{held, hold_from, link, player, refusal, with};
use crate::testkit::{Kit, manila};

/// Each round is about another hour, and nobody plays in two rounds, so only the race decides. Among the 64 are a block
/// and 15 or 16 walk-ins; the others are players.
async fn rounds(db: PgPool, rounds: Range<usize>) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let count = rounds.len() as i64;
    let mut blocks = 0;
    for round in rounds {
        let hour = format!("2027-03-{:02} {:02}:00", 2 + round / 17, 6 + round % 17);
        let start = manila(&hour);
        let end = start + SignedDuration::from_hours(1);
        let area = json!({"court_ids": [2], "starts_at": start, "ends_at": end});
        let look = kit.post("/api/staff/blocks/look", &ben, area.clone());
        let block = with(
            area,
            json!({"reason": "rain", "seen": look.await.1["seen"]}),
        );
        let sale = json!({"court_id": 2, "hours": [start], "name": "Leo", "method": "cash"});
        // The block stands at another place in each round, so that it is among the first now and then.
        let place = round % 64;
        let all = join_all((0..64).map(|n| {
            let (kit, ben, block, sale) = (&kit, &ben, block.clone(), sale.clone());
            let form = player(kit, round * 64 + n, 2, &[&hour]);
            async move {
                if n == place {
                    kit.post("/api/staff/blocks", ben, block).await
                } else if n % 4 == 0 {
                    kit.post("/api/staff/walk-ins", ben, sale).await
                } else {
                    hold_from(kit, &format!("10.{round}.{n}.1"), &form).await
                }
            }
        }))
        .await;
        let worked = all.iter().filter(|(s, _)| *s == StatusCode::OK).count();
        assert_eq!(worked, 1, "round {round}");
        blocks += i64::from(all[place].0 == StatusCode::OK);
        for (n, answer) in all.iter().enumerate() {
            let why = if n == place { "hits_changed" } else { "taken" };
            let right = answer.0 == StatusCode::OK || refusal(answer) == (409, why);
            assert!(right, "round {round}, number {n}: {answer:?}");
        }
    }
    // Nothing is left of those who were slower.
    let sold = count - blocks;
    assert_eq!(kit.count("select count(*) from block").await, blocks);
    assert_eq!(kit.count("select count(*) from booking").await, sold);
    assert_eq!(kit.count("select count(*) from booking_line").await, sold);
    assert_eq!(kit.count("select count(*) from court_hour").await, count);
    assert_eq!(kit.count("select count(*) from request").await, count);
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_no_lost_update_court_hour(db: PgPool) {
    rounds(db, 0..25).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_6_the_database_refuses_double_bookings(db: PgPool) {
    rounds(db, 25..50).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_26_one_court_hour_has_one_owner(db: PgPool) {
    rounds(db, 50..75).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_26_sixty_four_at_the_same_moment(db: PgPool) {
    rounds(db, 75..100).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_26_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    let seven = &["2027-03-03 19:00"];
    let (ana, leo) = (player(&kit, 1, 2, seven), player(&kit, 2, 2, seven));
    let (ana, leo) = tokio::join!(
        hold_from(&kit, "198.51.100.1", &ana),
        hold_from(&kit, "198.51.100.2", &leo)
    );
    let slower = if ana.0 == StatusCode::OK { leo } else { ana };
    assert_eq!(refusal(&slower), (409, "taken"));
    let message = slower.1["message"].as_str().expect("a sentence");
    assert!(message.starts_with("Someone was faster"), "{message}");
    // The day comes along, so that the page can show free times at once.
    let hours = slower.1["data"]["hours"].as_array().expect("free times");
    let starts_at = json!(manila(seven[0]));
    let hour = hours.iter().find(|h| h["starts_at"] == starts_at);
    assert_eq!(hour.expect("7 PM")["free_courts"], json!([1, 3, 4, 5]));
    assert_eq!(kit.count("select count(*) from booking").await, 1);
}

/// "Any court" at the same moment: everybody gets one until all five are gone, and nobody waits in a circle.
#[sqlx::test(migrations = "../../migrations")]
async fn five_courts_for_eight_players_who_take_any(db: PgPool) {
    let kit = Kit::venue(db).await;
    let evening = ["2027-03-03 19:00", "2027-03-03 20:00"];
    let all = join_all((0..8).map(|n| {
        let kit = &kit;
        let form = with(player(kit, n, 1, &evening), json!({"court_id": null}));
        async move { hold_from(kit, &format!("198.51.100.{n}"), &form).await }
    }))
    .await;
    let mut courts: Vec<_> = all
        .iter()
        .filter(|(s, _)| *s == StatusCode::OK)
        .map(|(_, a)| a["booking"]["slot"]["court_id"].as_i64())
        .collect();
    courts.sort();
    let one_each: Vec<Option<i64>> = (1..=5).map(Some).collect();
    assert_eq!(courts, one_each, "{all:?}");
    let others: Vec<&(StatusCode, Value)> = all.iter().filter(|(s, _)| *s != 200).collect();
    assert!(others.iter().all(|a| refusal(a) == (409, "taken")));
}

/// Ana sends proof while a block takes her hour, and other holds ran out that nobody tidied up. Whoever is first, both
/// get an answer.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_race_for_court_proof_against_block(db: PgPool) {
    let kit = Kit::venue(db).await;
    for round in 0..10 {
        let (today, day) = (2 + round, 3 + round);
        let hers = format!("2027-03-{day:02} 19:00");
        let later = format!("2027-03-{day:02} 20:00");
        kit.at(&format!("2027-03-{today:02} 09:00:00"));
        held(&kit, 100 + round, 3, &[&later]).await;
        let now = format!("2027-03-{today:02} 09:20:00");
        kit.at(&now);
        let form = kit.ana(&[&hers]);
        let (status, answer) = hold_from(&kit, &format!("198.51.100.{round}"), &form).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let ana = link(&answer);
        let ben = kit.sign_in("Ben").await;
        let area = json!({
            "court_ids": [2], "starts_at": manila(&hers), "ends_at": manila(&later), "reason": "rain",
        });
        let look = kit.post("/api/staff/blocks/look", &ben, area.clone()).await;
        let area = with(area, json!({"seen": look.1["seen"]}));
        let proof = prove(&kit, &ana).boxed_local();
        let block = kit.post("/api/staff/blocks", &ben, area).boxed_local();
        let proof_first = round % 2 == 0;
        let both = if proof_first {
            vec![proof, block]
        } else {
            vec![block, proof]
        };
        let lock = "select id from booking where name = 'Ana Cruz' and state = 'held' for update";
        let answers = kit.behind_a_lock(lock, &now, both).await;
        let status: Vec<_> = answers.iter().map(|(status, _)| status.as_u16()).collect();
        if proof_first {
            assert_eq!(status, [200, 409], "round {round}: {answers:?}");
            assert_eq!(answers[0].1["state"], "to_check");
            assert_eq!(answers[1].1["code"], "hits_changed");
        } else {
            assert_eq!(status, [200, 200], "round {round}: {answers:?}");
            assert_eq!(answers[1].1["state"], "no_court");
        }
    }
}
