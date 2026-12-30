//! For tests of emails: a Resend that runs on this computer, and a booking without the pages in front of it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::routing::post;
use axum::{Json, Router, extract::State};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Letter, queue, send_due};
use crate::bookings;
use crate::testkit::{Kit, manila};

/// How the service behaves.
#[derive(Clone, Copy, Default)]
pub enum Kind {
    #[default]
    Fine,
    Down,
    Slow,
    /// Wants a pause of 7 seconds.
    Busy,
    WrongKey,
    BadAddress,
    /// The email goes out, but the answer says that something broke.
    TakesItAndFails,
    /// Nothing goes out, but the service remembers the key and what came with it.
    OnlyNotesTheKey,
}

#[derive(Clone)]
pub struct Sent {
    /// The Idempotency-Key.
    pub key: String,
    /// The name that the service gave it.
    pub id: String,
    pub body: Value,
}

#[derive(Default)]
struct Inner {
    kind: Kind,
    asked: usize,
    /// What came first with each key.
    first: HashMap<String, Value>,
    sent: Vec<Sent>,
}

pub struct Fake(Arc<Mutex<Inner>>);

impl Fake {
    /// Starts the service, and from now on the app sends its emails there.
    pub async fn start(kit: &mut Kit) -> Self {
        let inner = Arc::new(Mutex::new(Inner::default()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a free port");
        let address = listener.local_addr().expect("address");
        let site = Router::new()
            .route("/emails", post(take))
            .with_state(inner.clone());
        tokio::spawn(async move { axum::serve(listener, site).await });
        Arc::make_mut(&mut kit.app.settings).resend_url = format!("http://{address}");
        Self(inner)
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().expect("fake")
    }

    pub fn set(&self, kind: Kind) {
        self.inner().kind = kind;
    }

    /// How many requests came in, good or bad.
    pub fn asked(&self) -> usize {
        self.inner().asked
    }

    /// What went out to people.
    pub fn sent(&self) -> Vec<Sent> {
        self.inner().sent.clone()
    }
}

type Reply = (StatusCode, HeaderMap, Json<Value>);

fn refused(status: u16, name: &str, message: &str) -> Reply {
    let status = StatusCode::from_u16(status).expect("status");
    let body = json!({"statusCode": status.as_u16(), "name": name, "message": message});
    (status, HeaderMap::new(), Json(body))
}

async fn take(
    State(inner): State<Arc<Mutex<Inner>>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Reply {
    let kind = {
        let mut inner = inner.lock().expect("fake");
        inner.asked += 1;
        inner.kind
    };
    match kind {
        Kind::Fine | Kind::TakesItAndFails | Kind::OnlyNotesTheKey => {}
        Kind::Slow => tokio::time::sleep(Duration::from_millis(60)).await,
        Kind::Down => return refused(503, "service_unavailable", "Down"),
        Kind::Busy => {
            let (status, mut headers, body) = refused(429, "rate_limit_exceeded", "Slow down");
            headers.insert(header::RETRY_AFTER, HeaderValue::from_static("7"));
            return (status, headers, body);
        }
        Kind::WrongKey => return refused(400, "validation_error", "API key is invalid"),
        Kind::BadAddress => return refused(422, "validation_error", "Invalid `to` field."),
    }
    assert_eq!(headers[header::AUTHORIZATION], "Bearer made-up");
    let key = headers["idempotency-key"].to_str().expect("key").to_owned();
    let mut inner = inner.lock().expect("fake");
    if *inner.first.entry(key.clone()).or_insert(body.clone()) != body {
        return refused(409, "invalid_idempotent_request", "Other body");
    }
    if matches!(kind, Kind::OnlyNotesTheKey) {
        return refused(500, "application_error", "Something broke");
    }
    let known = inner.sent.iter().find(|sent| sent.key == key).cloned();
    let sent = match known {
        Some(old) => old,
        None => {
            let id = Uuid::new_v4().to_string();
            let new = Sent { key, id, body };
            inner.sent.push(new.clone());
            new
        }
    };
    if matches!(kind, Kind::TakesItAndFails) {
        return refused(500, "application_error", "Something broke");
    }
    (
        StatusCode::OK,
        HeaderMap::new(),
        Json(json!({"id": sent.id})),
    )
}

/// A booking of Ana's at ₱400 an hour, with its payment by GCash that arrived just now.
pub async fn booked(kit: &Kit, state: &str, name: &str, court: i32, hours: &[&str]) -> Uuid {
    let hours: Vec<Timestamp> = hours.iter().map(|hour| manila(hour)).collect();
    let ends = hours[hours.len() - 1] + SignedDuration::from_hours(1);
    let now = kit.app.clock.now().to_sqlx();
    let amounts = rules::amounts(Money::from(400 * hours.len() as i64), None);
    let mut tx = kit.app.db.begin().await.expect("begin");
    let (id, code) = (Uuid::now_v7(), bookings::new_code(&mut tx).await);
    sqlx::query(
        "insert into booking (id, code, link_secret, state, channel, name, email, email_key, court_id, starts_at,
           ends_at, play_day, listed, before_vat, vat, total, made_at, proof_at)
         values ($1, $2, $3, $4, 'online', $5, 'ana@example.com', 'ana@example.com', $6, $7, $8, $9, $10, $11, $12,
           $10, $13, $13)",
    )
    .bind(id)
    .bind(code.expect("code"))
    .bind(vec![7u8; 32])
    .bind(state)
    .bind(name)
    .bind(court)
    .bind(hours[0].to_sqlx())
    .bind(ends.to_sqlx())
    .bind(rules::day_of(hours[0]).to_sqlx())
    .bind(amounts.total)
    .bind(amounts.before_vat)
    .bind(amounts.vat)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("booking");
    let hours: Vec<_> = hours.iter().map(|hour| hour.to_sqlx()).collect();
    for sql in [
        "insert into booking_line (booking_id, court_id, starts_at, price)
         select $1, $2, h, 400 from unnest($3::timestamptz[]) h",
        "insert into court_hour (booking_id, court_id, starts_at) select $1, $2, h from unnest($3::timestamptz[]) h",
    ] {
        let hours = sqlx::query(sql).bind(id).bind(court).bind(&hours);
        hours.execute(&mut *tx).await.expect("hours");
    }
    sqlx::query(
        "insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, arrived_on, sent_at)
         values ($1, $2, 'gcash', '1234 567 890123', '1234567890123', $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(amounts.total)
    .bind(rules::day_of(kit.app.clock.now()).to_sqlx())
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("payment");
    tx.commit().await.expect("commit");
    id
}

/// What Ben's "Money arrived, approve" does.
pub async fn approve(kit: &Kit, booking: Uuid) {
    let now = kit.app.clock.now();
    let mut tx = kit.app.db.begin().await.expect("begin");
    sqlx::query(
        "update payment set decision = 'approved', decided_at = $2, amount_arrived = amount_due where booking_id = $1",
    )
    .bind(booking)
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await
    .expect("decision");
    bookings::confirm(&mut tx, now, booking)
        .await
        .expect("confirmed");
    tx.commit().await.expect("commit");
}

/// The job behind the PDFs.
pub async fn files(kit: &Kit) {
    crate::sales::make_files(&kit.app).await.expect("files");
}

/// Runs the job once in each of these minutes.
pub async fn minutes(kit: &Kit, from: &str, minutes: Range<i64>) {
    for minute in minutes {
        let now = manila(from) + SignedDuration::from_mins(minute);
        kit.app.clock.freeze(now);
        send_due(&kit.app).await.expect("job");
    }
}

pub fn letter(kind: &'static str, booking: Uuid) -> Letter<'static> {
    Letter {
        kind,
        to: "ana@example.com",
        booking: Some(booking),
        ..Default::default()
    }
}

pub async fn queued(kit: &Kit, letter: Letter<'_>) -> Uuid {
    let mut db = kit.app.db.acquire().await.expect("db");
    queue(&mut db, kit.app.clock.now(), letter)
        .await
        .expect("queued");
    sqlx::query_scalar("select id from email order by id desc limit 1")
        .fetch_one(&mut *db)
        .await
        .expect("id")
}
