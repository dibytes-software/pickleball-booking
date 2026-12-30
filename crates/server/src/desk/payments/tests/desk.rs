//! The counter page: the queue, the counts and the day.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;

use super::{Proof, approve, close_court, proof};
use crate::testkit::{As, Kit};

async fn desk(kit: &Kit, who: &As) -> Value {
    let (status, desk) = kit.get("/api/staff/desk", who).await;
    assert_eq!(status, StatusCode::OK, "{desk}");
    desk
}

fn names(desk: &Value) -> Vec<&str> {
    let lines = desk["to_check"].as_array().expect("queue").iter();
    lines
        .map(|line| line["name"].as_str().expect("name"))
        .collect()
}

/// Proofs at 5:01, 5:03 and 5:02 PM. The one of 5:03 plays at 6 PM and is urgent, and still comes last.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_25_order_of_the_queue(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:05:00");
    let ben = kit.sign_in("Ben").await;
    for (court, name, sent_at, hour) in [
        (1, "Ana", "2027-03-03 17:01", "2027-03-03 20:00"),
        (2, "Leo", "2027-03-03 17:03", "2027-03-03 18:00"),
        (3, "Mia", "2027-03-03 17:02", "2027-03-03 20:00"),
    ] {
        let sent = Proof {
            name,
            court,
            hours: &[hour],
            sent_at,
            number: &format!("4000 000{court}"),
            ..Default::default()
        };
        proof(&kit, sent).await;
    }
    let desk = desk(&kit, &ben).await;
    assert_eq!(names(&desk), ["Ana", "Mia", "Leo"]);
    let urgent: Vec<_> = (0..3)
        .map(|i| desk["to_check"][i]["urgent"].clone())
        .collect();
    assert_eq!(urgent, [false, false, true]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_15_the_desk_in_one_look(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:16:00");
    let ben = kit.sign_in("Ben").await;
    let ana = proof(
        &kit,
        Proof {
            sent_at: "2027-03-03 17:06",
            ..Default::default()
        },
    )
    .await;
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
    approve(&kit, &ben, &leo, "400.00").await;
    let now = desk(&kit, &ben).await;
    let line = &now["to_check"][0];
    assert_eq!(line["code"], ana.code);
    assert_eq!(line["slot"]["court"], "Court 2");
    assert_eq!(line["slot"]["starts_at"], "2027-03-03T11:00:00Z");
    assert_eq!(line["amount_due"], "400.00");
    assert_eq!(line["sent_at"], "2027-03-03T09:06:00Z");
    assert_eq!(line["urgent"], false, "waited 10 minutes exactly");
    assert_eq!(
        (&now["to_check_total"], &now["to_settle_total"]),
        (&1.into(), &0.into())
    );
    assert_eq!(now["paper_missing_total"], 1);
    assert_eq!(now["day"]["day"], "2027-03-03");
    assert_eq!(now["day"]["taken"].as_array().expect("hours").len(), 2);

    kit.at("2027-03-03 17:16:01");
    assert_eq!(desk(&kit, &ben).await["to_check"][0]["urgent"], true);
    close_court(&kit, &leo, &["2027-03-03 19:00"]).await;
    assert_eq!(desk(&kit, &ben).await["to_settle_total"], 1);
    let (status, other) = kit.get("/api/staff/desk?day=2027-03-06", &ben).await;
    assert_eq!(
        (status, &other["day"]["day"]),
        (StatusCode::OK, &"2027-03-06".into())
    );
    let (status, _) = kit.get("/api/staff/desk?day=tomorrow", &ben).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Counts what sqlx reports for every question to the database.
struct Questions(Arc<AtomicUsize>);

impl<S: tracing::Subscriber> Layer<S> for Questions {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if event.metadata().target() == "sqlx::query" {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_desk_asks_as_often_for_one_row_as_for_many(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:30:00");
    let ben = kit.sign_in("Ben").await;
    let count = Arc::new(AtomicUsize::new(0));
    // Only this thread, and the test runs on this thread alone.
    let _listening = tracing_subscriber::registry()
        .with(Questions(count.clone()))
        .set_default();
    let mut asked = Vec::new();
    for places in [0..1, 1..60] {
        for place in places {
            let (court, hour) = (1 + place % 5, 6 + place / 5);
            let sent = Proof {
                court,
                hours: &[&format!("2027-03-02 {hour:02}:00")],
                number: &format!("3000 {place:04}"),
                ..Default::default()
            };
            proof(&kit, sent).await;
        }
        // The first look of a connection also asks for types; what counts is a look like any other.
        desk(&kit, &ben).await;
        count.store(0, Ordering::Relaxed);
        let seen = desk(&kit, &ben).await;
        asked.push((names(&seen).len(), count.load(Ordering::Relaxed)));
    }
    assert_eq!((asked[0].0, asked[1].0), (1, 50), "at most 50 lines");
    assert!(asked[0].1 > 3, "the questions are counted");
    assert_eq!(asked[0].1, asked[1].1);
}
