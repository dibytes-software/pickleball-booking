use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode, Uri, header};
use sqlx::PgPool;
use uuid::Uuid;

use super::watcher;
use crate::copies::check;
use crate::mail::{self, Letter};
use crate::testkit::{As, Kit, manila};
use crate::venues::tests::{Two, twins};

/// A watcher on this computer that writes down what it is told.
pub async fn watcher_for(kit: &mut Kit) -> Arc<Mutex<Vec<String>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let book = told.clone();
    let take = async move |uri: Uri| book.lock().expect("book").push(uri.path().to_owned());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port");
    let at = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().fallback(take)).await });
    let settings = Arc::make_mut(&mut kit.app.settings);
    settings.watch_hourly_copy_url = format!("{at}/hourly-copy");
    settings.watch_emails_url = format!("{at}/emails");
    settings.watch_nightly_check_url = format!("{at}/nightly-check");
    told
}

pub fn heard(told: &Mutex<Vec<String>>) -> Vec<String> {
    std::mem::take(&mut *told.lock().expect("book"))
}

#[sqlx::test(migrations = "../../migrations")]
async fn watch_4_an_email_that_waits_more_than_30_minutes_is_reported(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let told = watcher_for(&mut kit).await;
    let letter = Letter {
        kind: "trouble",
        to: "carla@example.com",
        ..Default::default()
    };
    let mut db = kit.app.db.acquire().await.expect("db");
    mail::queue(&mut db, manila("2027-03-03 19:00"), letter)
        .await
        .expect("queued");
    kit.at("2027-03-03 19:30:00");
    watcher::emails(&kit.app).await.expect("looked");
    kit.at("2027-03-03 19:30:01");
    watcher::emails(&kit.app).await.expect("looked");
    assert_eq!(heard(&told), ["/emails", "/emails/fail"]);
}

/// The watcher misses the signal and writes to the owner. Nothing tells it that all is well.
#[sqlx::test(migrations = "../../migrations")]
async fn watch_1_without_its_database_the_app_gives_no_signal(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let told = watcher_for(&mut kit).await;
    kit.app.db.close().await;
    assert!(watcher::emails(&kit.app).await.is_err());
    assert_eq!(heard(&told), [""; 0]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn watch_5_the_nightly_check_reports_a_changed_log_entry(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let told = watcher_for(&mut kit).await;
    let folder = tempfile::tempdir().expect("folder");
    let settings = Arc::make_mut(&mut kit.app.settings);
    settings.copy_endpoint = format!("file://{}", folder.path().display());
    let mut tx = kit.app.db.begin().await.expect("begin");
    let entry = crate::activity::Entry {
        by: crate::activity::By::System,
        action: "test.done",
        booking: None,
        old: None,
        new: None,
        reason: None,
    };
    crate::activity::write(&mut tx, manila("2027-03-03 10:00"), entry)
        .await
        .expect("entry");
    tx.commit().await.expect("commit");

    kit.at("2027-03-03 04:00");
    crate::copies::make(&kit.app).await.expect("copies");
    crate::copies::make(&kit.app).await.expect("copies");
    assert_eq!(
        heard(&told),
        ["/hourly-copy", "/nightly-check"],
        "each once"
    );

    sqlx::raw_sql(
        "alter table activity_log disable trigger user; update activity_log set who = 'x'",
    )
    .execute(&kit.admin)
    .await
    .expect("tampered");
    let day = rules::day_of(manila("2027-03-04 04:00"));
    check::nightly(&kit.app, day).await.expect("checked");
    assert_eq!(heard(&told), ["/nightly-check/fail"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_26_alive_and_ready_and_counters(db: PgPool) {
    super::counters::handle(); // the program does this first of all, in logs::start
    let kit = Kit::venue(db).await;
    assert_eq!(kit.get("/healthz", &As::Player).await.0, StatusCode::OK);
    assert_eq!(kit.get("/readyz", &As::Player).await.0, StatusCode::OK);
    assert_eq!(
        kit.get("/metrics", &As::Player).await.0,
        StatusCode::NOT_FOUND
    );
    super::compare_clocks(&kit.app).await.expect("compared");
    let request = kit
        .request(Method::GET, "/metrics", &As::Player, Uuid::now_v7())
        .header(header::AUTHORIZATION, "Bearer made-up")
        .body(axum::body::Body::empty());
    let (status, text) = kit.raw(request.expect("request")).await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(text).expect("text");
    for counter in [
        "http_request_duration_seconds_bucket{method=\"GET\",route=\"/readyz\",status=\"200\",le=\"0.3\"}",
        "payments_waiting 0",
        "emails_waiting 0",
        "email_oldest_waiting_seconds 0",
        "clock_difference_seconds ",
        "database_answers 1",
    ] {
        assert!(text.contains(counter), "{counter} is missing in\n{text}");
    }

    // The database is gone.
    kit.app.db.close().await;
    assert_eq!(kit.get("/healthz", &As::Player).await.0, StatusCode::OK);
    let (status, _) = kit.get("/readyz", &As::Player).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

/// A booking that is refused because too many hours wait already. The counter says which limit it was, and not who.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_26_refused_open_hours_are_counted(db: PgPool) {
    let counters = super::counters::handle();
    let kit = Kit::venue(db).await;
    let evening = |day: u8| {
        let hours = [18, 19, 20, 21].map(|hour| format!("2027-03-0{day} {hour}:00"));
        kit.ana(&hours.each_ref().map(String::as_str))
    };
    for (day, expected) in [(3, 200), (4, 200), (5, 409)] {
        let (status, answer) = kit.post("/api/bookings", &As::Player, evening(day)).await;
        assert_eq!(status, expected, "{answer}");
        sqlx::query("update booking set state = 'to_check'")
            .execute(&kit.admin)
            .await
            .expect("proof");
    }
    let text = counters.render();
    let counted = "open_hours_refused_total{limit=\"person\"} ";
    assert!(text.contains(counted), "{counted} is missing in\n{text}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_26_not_ready_while_a_table_change_is_missing(db: PgPool) {
    let kit = Kit::venue(db).await;
    sqlx::raw_sql("delete from _sqlx_migrations where version = 5")
        .execute(&kit.admin)
        .await
        .expect("older tables");
    let (status, _) = kit.get("/readyz", &As::Player).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

/// One watcher and one list of counters for the whole installation. Both venues count, whoever is asked.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_63_signals_and_counters_speak_for_every_venue(db: PgPool) {
    super::counters::handle();
    let (mut first, second) = twins(db).await;
    let told = watcher_for(&mut first).await;
    for (kit, since) in [(&first, "2027-03-03 19:20"), (&second, "2027-03-03 18:50")] {
        let letter = Letter {
            kind: "trouble",
            to: "carla@example.com",
            ..Default::default()
        };
        let mut db = kit.app.db.acquire().await.expect("db");
        mail::queue(&mut db, manila(since), letter)
            .await
            .expect("queued");
        kit.at("2027-03-03 19:30");
    }
    let two = Two::of(first, second);
    watcher::emails(&two.first.app).await.expect("looked");
    assert_eq!(heard(&told), ["/emails/fail"]);

    assert!(super::measure(&two.first.app).await);
    let text = super::counters::handle().render();
    for counter in ["emails_waiting 2", "email_oldest_waiting_seconds 2400"] {
        assert!(text.contains(counter), "{counter} is missing in\n{text}");
    }

    // The database of one venue is away: no signal, and the watcher misses it. The counters go on with the others.
    two.second.app.db.close().await;
    assert!(!super::measure(&two.first.app).await);
    let text = super::counters::handle().render();
    assert!(text.contains("emails_waiting 1"), "{text}");
    assert!(watcher::emails(&two.first.app).await.is_err());
    assert_eq!(heard(&told), [""; 0]);
}
