//! What tests share: the invented test venue, a clock that stands still, and people who are signed in.
//!
//! ```ignore
//! #[sqlx::test(migrations = "../../migrations")]
//! async fn gv_13_hold_ends_at_15_minutes(db: sqlx::PgPool) {
//!     let kit = Kit::venue(db).await;
//!     kit.at("2027-03-03 19:00:00");
//!     let (status, answer) = kit.post("/api/bookings", &As::Player, json!({ … })).await;
//! }
//! ```

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use futures_util::future::{LocalBoxFuture, join, join_all};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;

use crate::config::Settings;
use crate::people::access;
use crate::{App, auth, website};

pub struct Kit {
    pub app: App,
    /// The owner of the tables, for looking behind the app's back.
    pub admin: PgPool,
    web: axum::Router,
}

/// Who sends a request.
#[derive(Clone)]
pub enum As {
    /// Nobody in particular.
    Player,
    /// What stands after the # of a private link.
    Link(String),
    /// A signed-in person; get one from `Kit::sign_in`.
    Staff(String),
    /// A signed-in owner who types a fresh code with every request, ten times; get one from
    /// `Kit::sign_in_with_codes`.
    Codes(String, Arc<Mutex<Vec<String>>>),
}

/// A moment in Manila: "2027-03-03 19:00" or with seconds.
pub fn manila(text: &str) -> Timestamp {
    let time: jiff::civil::DateTime = text.parse().expect("a moment");
    jiff::tz::offset(8).to_timestamp(time).expect("a moment")
}

/// The files of the program that hold these words, without tests and comments: for "only one part does this".
pub fn written_in(words: &str) -> Vec<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut folders = vec![src.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("folder") {
            let path = entry.expect("entry").path();
            let of_tests = ["tests", "tests.rs", "testing.rs", "testkit.rs"];
            if of_tests.iter().any(|end| path.ends_with(end)) {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("source");
                let code = text.split("#[cfg(test)]\nmod tests {").next();
                let mut lines = code.unwrap_or_default().lines();
                if lines.any(|l| l.contains(words) && !l.trim_start().starts_with("//")) {
                    let name = path.strip_prefix(&src).expect("inside");
                    found.push(name.display().to_string());
                }
            }
        }
    }
    found.sort();
    found
}

impl Kit {
    /// A new system: tables, and nothing in them. The app gets its own limited login, as on the live site.
    pub async fn empty(admin: PgPool) -> Self {
        let options = admin.connect_options().as_ref().clone();
        let db = PgPoolOptions::new()
            .max_connections(20)
            .after_connect(|c, _| {
                Box::pin(async move {
                    sqlx::query("set role booking_app")
                        .execute(c)
                        .await
                        .map(|_| ())
                })
            })
            .connect_with(options)
            .await
            .expect("database");
        let app = App::new(db, settings(), reqwest::Client::new());
        app.clock.freeze(manila("2027-03-01 09:00"));
        let kit = Self {
            web: axum::Router::new(),
            app,
            admin,
        };
        // Tests ask more often than people. The limits have their own test.
        kit.with(|app| app.limits = Arc::new(access::Limits::new(&app.clock, 1000)))
    }

    /// The same system with something else set, such as `kit.with(|app| app.http = …)`.
    pub fn with(mut self, change: impl FnOnce(&mut App)) -> Self {
        change(&mut self.app);
        self.web = website(self.app.clone());
        self
    }

    /// The test venue of requirements.md: 5 courts, 6 AM to 11 PM, ₱300 on weekdays before 4 PM, ₱400 from 4 PM,
    /// ₱450 on weekends. Open for booking, still without a BIR permit. Clerks Ben and Mia, owner Carla.
    pub async fn venue(admin: PgPool) -> Self {
        let kit = Self::empty(admin).await;
        sqlx::raw_sql(include_str!("testkit.sql"))
            .execute(&kit.admin)
            .await
            .expect("test venue");
        kit
    }

    /// Sets the clock, in Manila time.
    pub fn at(&self, text: &str) {
        self.app.clock.freeze(manila(text));
    }

    /// Certificate and permit are in: from now on approvals make invoices, and the next one is `last` + 1.
    pub async fn permit(&self, last: i32) {
        sqlx::query(
            "update venue set certificate_number = 'AC_000_032027_000001', certificate_date = '2027-02-01',
             permit_number = 'PERMIT-2027-0001', permit_date = '2027-02-20', invoices_since = $1",
        )
        .bind(self.app.clock.now().to_sqlx())
        .execute(&self.admin)
        .await
        .expect("permit");
        sqlx::query("update number_series set last_number = $1 where kind = 'invoice'")
            .bind(last)
            .execute(&self.admin)
            .await
            .expect("series");
    }

    /// Ben, Mia or Carla with a fresh session.
    pub async fn sign_in(&self, name: &str) -> As {
        let token = auth::as_text(&auth::new_secret());
        let now = self.app.clock.now().to_sqlx();
        sqlx::query(
            "insert into session (staff_id, token_hash, signed_in_at, last_used_at)
             select id, $2, $3, $3 from staff where name = $1
             on conflict (staff_id) do update set token_hash = $2, signed_in_at = $3, last_used_at = $3",
        )
        .bind(name)
        .bind(auth::hash(&token))
        .bind(now)
        .execute(&self.admin)
        .await
        .expect("session");
        sqlx::query("update staff set password_set_at = $2 where name = $1")
            .bind(name)
            .bind(now)
            .execute(&self.admin)
            .await
            .expect("password age");
        As::Staff(token)
    }

    /// Carla with a fresh session and ten codes, for addresses that ask for the second step.
    pub async fn sign_in_with_codes(&self, name: &str) -> As {
        let As::Staff(token) = self.sign_in(name).await else {
            unreachable!("sign_in gives a session")
        };
        let mut db = self.app.db.acquire().await.expect("connection");
        let staff: i32 = sqlx::query_scalar("select id from staff where name = $1")
            .bind(name)
            .fetch_one(&mut *db)
            .await
            .expect("person");
        let codes = access::new_backup_codes(&mut db, staff).await;
        As::Codes(token, Arc::new(Mutex::new(codes.expect("codes"))))
    }

    pub async fn get(&self, path: &str, who: &As) -> (StatusCode, Value) {
        self.send(Method::GET, path, who, Uuid::now_v7(), Value::Null)
            .await
    }

    pub async fn post(&self, path: &str, who: &As, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, who, Uuid::now_v7(), body)
            .await
    }

    /// With a chosen Idempotency-Key, to send the same request twice.
    pub async fn send(
        &self,
        method: Method,
        path: &str,
        who: &As,
        once: Uuid,
        body: Value,
    ) -> (StatusCode, Value) {
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let request = self
            .request(method, path, who, once)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body);
        let (status, bytes) = self.raw(request.expect("request")).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// The start of a request with everything a browser would send along. For uploads and for changing headers.
    pub fn request(
        &self,
        method: Method,
        path: &str,
        who: &As,
        once: Uuid,
    ) -> axum::http::request::Builder {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("idempotency-key", once.to_string())
            .header(header::ORIGIN, &self.app.settings.public_url)
            .header("sec-fetch-site", "same-origin")
            .header(&self.app.settings.client_address_header, "203.0.113.7");
        match who {
            As::Player => request,
            As::Link(link) => request.header(header::AUTHORIZATION, format!("Booking {link}")),
            As::Staff(token) => request.header(header::COOKIE, format!("{}={token}", auth::COOKIE)),
            As::Codes(token, codes) => {
                let code = codes.lock().expect("codes").pop();
                request
                    .header(header::COOKIE, format!("{}={token}", auth::COOKIE))
                    .header("second-step", code.expect("a code is left"))
            }
        }
    }

    /// The whole answer with its headers.
    pub async fn answer(&self, request: Request<Body>) -> Response {
        self.web.clone().oneshot(request).await.expect("answer")
    }

    pub async fn raw(&self, request: Request<Body>) -> (StatusCode, Vec<u8>) {
        let response = self.answer(request).await;
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        (status, bytes.to_vec())
    }

    /// One value from the database, such as `kit.count("select count(*) from email").await`.
    pub async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.admin)
            .await
            .expect("count")
    }

    /// Somebody else holds what `lock` locks. The requests run into it one after the other, so that the first one is
    /// also served first. Then the clock moves to `until`, and the lock goes. Gives the answers in the same order.
    pub async fn behind_a_lock(
        &self,
        lock: &'static str,
        until: &str,
        requests: Vec<LocalBoxFuture<'_, (StatusCode, Value)>>,
    ) -> Vec<(StatusCode, Value)> {
        let mut other = self.admin.begin().await.expect("begin");
        sqlx::query(lock).execute(&mut *other).await.expect("lock");
        let all = requests.len();
        let in_turn = requests
            .into_iter()
            .enumerate()
            .map(|(n, request)| async move {
                self.until_so_many_wait(n).await;
                request.await
            });
        let release = async {
            self.until_so_many_wait(all).await;
            self.at(until);
            other.rollback().await.expect("rollback");
        };
        join(join_all(in_turn), release).await.0
    }

    async fn until_so_many_wait(&self, wanted: usize) {
        let waiting = "select count(*) from pg_stat_activity
            where datname = current_database() and wait_event_type = 'Lock'";
        for _ in 0..1000 {
            if self.count(waiting).await >= wanted as i64 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("fewer than {wanted} requests wait for the lock");
    }

    /// A form that Ana sends for one hour of court 2.
    pub fn ana(&self, hours: &[&str]) -> Value {
        json!({
            "court_id": 2, "hours": hours.iter().map(|h| manila(h)).collect::<Vec<_>>(), "name": "Ana Cruz",
            "email": "ana@example.com", "mobile": "0917 123 4567", "company": null, "discount": null,
        })
    }
}

fn settings() -> Settings {
    Settings {
        database_url: String::new(),
        public_url: "https://courts.example".into(),
        // 32 zero bytes. Only for tests.
        secret_key: "A".repeat(43) + "=",
        secret_key_before: None,
        resend_api_key: "made-up".into(),
        resend_webhook_secret: "whsec_bWFkZS11cC1mb3ItdGVzdHM=".into(),
        mail_from: "Test Courts <courts@example.com>".into(),
        resend_url: "http://127.0.0.1:9".into(),
        test_copy: false,
        mail_only_to: None,
        metrics_token: "made-up".into(),
        setup_code: Some("made-up-setup-code".into()),
        // Nothing is there. A test of the copies sets its own folder and key.
        copy_endpoint: "file:///made-up".into(),
        copy_bucket: "made-up".into(),
        copy_key_id: "made-up".into(),
        copy_key_secret: "made-up".into(),
        download_bucket: None,
        download_key_id: None,
        download_key_secret: None,
        copy_public_key: age::pq::Identity::generate().to_public(),
        watch_hourly_copy_url: "http://127.0.0.1:9/hourly-copy".into(),
        watch_nightly_check_url: "http://127.0.0.1:9/nightly-check".into(),
        watch_emails_url: "http://127.0.0.1:9/emails".into(),
        port: 0,
        client_address_header: "x-real-ip".into(),
        same_picture_limit: 25,
        limit_factor: 1,
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_app_can_neither_change_nor_delete_its_log(db: PgPool) {
    let kit = Kit::venue(db).await;
    let mut tx = kit.app.db.begin().await.expect("begin");
    let entry = crate::activity::Entry {
        by: crate::activity::By::System,
        action: "test.done",
        booking: None,
        old: None,
        new: Some(json!({"email": "ana@example.com"})),
        reason: Some("test"),
    };
    crate::activity::write(&mut tx, kit.app.clock.now(), entry)
        .await
        .expect("write");
    tx.commit().await.expect("commit");
    for sql in [
        "update activity_log set who = 'x'",
        "delete from activity_log",
        "truncate activity_log",
        "drop table activity_log",
    ] {
        assert!(
            sqlx::query(sql).execute(&kit.app.db).await.is_err(),
            "{sql} with the app's login"
        );
        if !sql.starts_with("drop") {
            assert!(
                sqlx::query(sql).execute(&kit.admin).await.is_err(),
                "{sql} with the owner's login"
            );
        }
    }
    assert_eq!(
        kit.count("select count(*) from activity_log_broken").await,
        0
    );
    // Behind the app's back, with the protection taken off:
    sqlx::raw_sql(
        "alter table activity_log disable trigger user; update activity_log set who = 'x'",
    )
    .execute(&kit.admin)
    .await
    .expect("tampered");
    assert_eq!(
        kit.count("select count(*) from activity_log_broken").await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_system_is_empty_and_answers(db: PgPool) {
    let kit = Kit::empty(db).await;
    for (table, rows) in [
        ("select count(*) from booking", 0),
        ("select count(*) from court", 0),
        ("select count(*) from staff", 0),
    ] {
        assert_eq!(kit.count(table).await, rows);
    }
    assert_eq!(kit.get("/healthz", &As::Player).await.0, StatusCode::OK);
    assert_eq!(
        kit.get("/api/nothing-here", &As::Player).await.0,
        StatusCode::NOT_FOUND
    );
}
