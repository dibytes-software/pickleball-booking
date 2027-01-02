//! For tests of emails: a Resend that runs on this computer, and a booking without the pages in front of it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::routing::get;
use axum::{Json, Router};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Letter, queue, send_due};
use crate::bookings;
use crate::clock::Clock;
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
    /// The key has "Sending access", as the runbook says.
    MayOnlySend,
    /// Takes emails, and has no answer to any question.
    TellsNothing,
}

/// So long a key is remembered.
const A_DAY: SignedDuration = SignedDuration::from_hours(24);
/// Resend gives up to 100. With fewer, the tests turn the page.
const ROWS: usize = 2;

#[derive(Clone)]
pub struct Sent {
    /// The Idempotency-Key.
    pub key: String,
    /// The name that the service gave it.
    pub id: String,
    pub body: Value,
    at: Timestamp,
    /// What the service says became of it.
    last_event: &'static str,
}

#[derive(Default)]
struct Inner {
    clock: Clock,
    kind: Kind,
    asked: usize,
    /// What came first with each key, and when.
    first: HashMap<String, (Value, Timestamp)>,
    sent: Vec<Sent>,
}

pub struct Fake(Arc<Mutex<Inner>>);

impl Fake {
    /// Starts the service, and from now on the app sends its emails there.
    pub async fn start(kit: &mut Kit) -> Self {
        let inner = Arc::new(Mutex::new(Inner {
            clock: kit.app.clock.clone(),
            ..Default::default()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a free port");
        let address = listener.local_addr().expect("address");
        let site = Router::new()
            .route("/emails", get(list).post(take))
            .route("/emails/{id}", get(one))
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

    pub fn happened(&self, email: Uuid, last_event: &'static str) {
        let (mut inner, key) = (self.inner(), email.to_string());
        let sent = inner.sent.iter_mut().filter(|sent| sent.key == key);
        sent.for_each(|sent| sent.last_event = last_event);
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

fn busy() -> Reply {
    let (status, mut headers, body) = refused(429, "rate_limit_exceeded", "Slow down");
    headers.insert(header::RETRY_AFTER, HeaderValue::from_static("7"));
    (status, headers, body)
}

/// What the service says to a question, unless it has an answer.
async fn no_answer(inner: &Mutex<Inner>) -> Option<Reply> {
    let kind = {
        let mut inner = inner.lock().expect("fake");
        inner.asked += 1;
        inner.kind
    };
    match kind {
        Kind::Fine | Kind::OnlyNotesTheKey => None,
        Kind::Slow => {
            tokio::time::sleep(Duration::from_millis(300)).await;
            None
        }
        Kind::Busy => Some(busy()),
        Kind::MayOnlySend => Some(refused(401, "restricted_api_key", "Only sends emails")),
        _ => Some(refused(503, "service_unavailable", "Down")),
    }
}

fn row(sent: &Sent) -> Value {
    // As in the documentation of Resend: "2026-04-03 22:13:42.674981+00"
    let at = sent
        .at
        .to_string()
        .replace('T', " ")
        .replace('Z', ".674981+00");
    json!({"id": sent.id, "to": sent.body["to"], "created_at": at, "last_event": sent.last_event})
}

/// The newest first, and without the tags.
async fn list(
    State(inner): State<Arc<Mutex<Inner>>>,
    Query(asked): Query<HashMap<String, String>>,
) -> Reply {
    if let Some(no) = no_answer(&inner).await {
        return no;
    }
    let inner = inner.lock().expect("fake");
    let before = match asked.get("after") {
        Some(id) => inner.sent.iter().position(|sent| sent.id == *id),
        None => Some(inner.sent.len()),
    };
    let before = &inner.sent[..before.expect("an email of the page before")];
    let rows: Vec<_> = before.iter().rev().take(ROWS).map(row).collect();
    let answer = json!({"object": "list", "has_more": before.len() > ROWS, "data": rows});
    (StatusCode::OK, HeaderMap::new(), Json(answer))
}

async fn one(State(inner): State<Arc<Mutex<Inner>>>, Path(id): Path<String>) -> Reply {
    if let Some(no) = no_answer(&inner).await {
        return no;
    }
    let inner = inner.lock().expect("fake");
    let Some(sent) = inner.sent.iter().find(|sent| sent.id == id) else {
        return refused(404, "not_found", "Email not found");
    };
    let mut answer = row(sent);
    answer["tags"] = sent.body["tags"].clone();
    (StatusCode::OK, HeaderMap::new(), Json(answer))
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
        Kind::Fine
        | Kind::TakesItAndFails
        | Kind::OnlyNotesTheKey
        | Kind::MayOnlySend
        | Kind::TellsNothing => {}
        Kind::Slow => tokio::time::sleep(Duration::from_millis(60)).await,
        Kind::Down => return refused(503, "service_unavailable", "Down"),
        Kind::Busy => return busy(),
        Kind::WrongKey => return refused(400, "validation_error", "API key is invalid"),
        Kind::BadAddress => return refused(422, "validation_error", "Invalid `to` field."),
    }
    assert_eq!(headers[header::AUTHORIZATION], "Bearer made-up");
    let key = headers["idempotency-key"].to_str().expect("key").to_owned();
    let mut inner = inner.lock().expect("fake");
    let now = inner.clock.now();
    let fresh = |at: Timestamp| now.duration_since(at) < A_DAY;
    inner.first.retain(|_, (_, at)| fresh(*at));
    let first = inner.first.entry(key.clone());
    if first.or_insert((body.clone(), now)).0 != body {
        return refused(409, "invalid_idempotent_request", "Other body");
    }
    if matches!(kind, Kind::OnlyNotesTheKey) {
        return refused(500, "application_error", "Something broke");
    }
    let mut known = inner.sent.iter();
    let known = known
        .rfind(|sent| sent.key == key && fresh(sent.at))
        .cloned();
    let sent = match known {
        Some(old) => old,
        None => {
            let id = Uuid::new_v4().to_string();
            let new = Sent {
                key,
                id,
                body,
                at: now,
                last_event: "sent",
            };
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
