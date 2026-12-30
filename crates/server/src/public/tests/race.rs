//! Many players at the same moment: 64 requests for one court hour, 100 rounds, in four parts that run side by side.

use std::ops::Range;

use axum::http::StatusCode;
use futures_util::future::join_all;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::{hold_from, player, refusal, with};
use crate::testkit::{Kit, manila};

/// Each round is about another hour, and nobody plays in two rounds, so only the race decides.
async fn rounds(db: PgPool, rounds: Range<usize>) {
    let kit = Kit::venue(db).await;
    let count = rounds.len() as i64;
    for round in rounds {
        let hour = format!("2027-03-{:02} {:02}:00", 2 + round / 17, 6 + round % 17);
        let all = join_all((0..64).map(|n| {
            let kit = &kit;
            let form = player(kit, round * 64 + n, 2, &[&hour]);
            async move { hold_from(kit, &format!("10.{round}.{n}.1"), &form).await }
        }))
        .await;
        let worked = all.iter().filter(|(s, _)| *s == StatusCode::OK).count();
        assert_eq!(worked, 1, "round {round}");
        for answer in all.iter().filter(|(s, _)| *s != StatusCode::OK) {
            assert_eq!(refusal(answer), (409, "taken"), "round {round}");
        }
    }
    // Nothing is left of those who were slower.
    assert_eq!(kit.count("select count(*) from booking").await, count);
    assert_eq!(kit.count("select count(*) from booking_line").await, count);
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
