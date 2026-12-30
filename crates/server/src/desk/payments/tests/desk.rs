//! The counter page: the queue, the counts and the day.

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use futures_util::future::join_all;
use serde_json::Value;
use sqlx::PgPool;
use tracing::field::{Field, Visit};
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
    close_court(&kit, &ben, &leo, &["2027-03-03 19:00"]).await;
    assert_eq!(desk(&kit, &ben).await["to_settle_total"], 1);
    let (status, other) = kit.get("/api/staff/desk?day=2027-03-06", &ben).await;
    assert_eq!(
        (status, &other["day"]["day"]),
        (StatusCode::OK, &"2027-03-06".into())
    );
    let (status, _) = kit.get("/api/staff/desk?day=tomorrow", &ben).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// The first words of every question to the database, as sqlx reports them.
#[derive(Clone, Default)]
struct Questions(Arc<Mutex<Vec<String>>>);

impl Questions {
    /// Those since the last time.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().expect("questions"))
    }
}

impl Visit for Questions {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "summary" {
            self.0.lock().expect("questions").push(format!("{value:?}"));
        }
    }
}

impl<S: tracing::Subscriber> Layer<S> for Questions {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if event.metadata().target() == "sqlx::query" {
            event.record(&mut self.clone());
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_desk_asks_the_same_questions_for_one_row_and_for_many(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:30:00");
    let ben = kit.sign_in("Ben").await;
    // A connection that opens later would add its own first question, "set role".
    let pool = &kit.app.db;
    let every = (0..pool.options().get_max_connections()).map(|_| pool.acquire());
    drop(join_all(every).await);
    let questions = Questions::default();
    // Only this thread, and the test runs on this thread alone.
    let _listening = tracing_subscriber::registry()
        .with(questions.clone())
        .set_default();
    let mut asked = Vec::new();
    for (places, shown) in [(0..1, 1), (1..60, 50)] {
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
        for _ in 0..10 {
            questions.take();
            let seen = desk(&kit, &ben).await;
            assert_eq!(names(&seen).len(), shown, "at most 50 lines");
            asked.push(questions.take());
        }
    }
    assert!(asked[0].len() > 3, "the questions are seen: {:?}", asked[0]);
    for look in &asked {
        assert_eq!(look, &asked[0]);
    }
}
