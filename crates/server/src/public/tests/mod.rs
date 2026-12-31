//! Players at the level of requests, against the test venue. The clock stands still at Mon 1 March 2027, 9 AM.

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::testkit::{As, Kit, manila};

mod choose;
mod holds;
mod private;
pub mod proofs;
mod race;
mod recheck;

/// The same form with some fields changed.
fn with(mut form: Value, changes: Value) -> Value {
    for (name, value) in changes.as_object().expect("fields") {
        form[name] = value.clone();
    }
    form
}

/// The form of invented player number `n`.
fn player(kit: &Kit, n: usize, court: i32, hours: &[&str]) -> Value {
    let changes = json!({
        "court_id": court, "name": format!("Player {n}"), "email": format!("p{n}@example.com"),
        "mobile": format!("0918{n:07}"),
    });
    with(kit.ana(hours), changes)
}

/// Asks for a hold from this internet address.
async fn hold_from(kit: &Kit, address: &str, form: &Value) -> (StatusCode, Value) {
    let mut request = kit
        .request(Method::POST, "/api/bookings", &As::Player, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(form.to_string()))
        .expect("request");
    let address = address.parse().expect("an address");
    request.headers_mut().insert("x-real-ip", address);
    let (status, answer) = kit.raw(request).await;
    (status, serde_json::from_slice(&answer).expect("JSON"))
}

/// A hold that has to work. Every player number comes from another address.
async fn held(kit: &Kit, n: usize, court: i32, hours: &[&str]) -> Value {
    let form = player(kit, n, court, hours);
    let (status, answer) = hold_from(kit, &format!("198.51.100.{n}"), &form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// The private link in the answer to a hold.
pub fn link(answer: &Value) -> As {
    let link = answer["link"].as_str().expect("a link");
    let (page, rest) = link.split_once('#').expect("a private link");
    assert_eq!(page, "https://courts.example/booking");
    As::Link(rest.to_owned())
}

/// The status and the code of a refusal.
fn refusal((status, answer): &(StatusCode, Value)) -> (u16, &str) {
    (status.as_u16(), answer["code"].as_str().unwrap_or("none"))
}

/// What the counter leaves behind when it blocks courts.
async fn block(kit: &Kit, courts: &[i32], from: &str, to: &str) {
    sqlx::query(
        "with new as (
           insert into block (id, court_ids, starts_at, ends_at, reason, made_at, made_by)
           select $1, $2, $3, $4, 'Rain', $3, min(id) from staff returning id)
         insert into court_hour (starts_at, court_id, block_id)
         select h, c, new.id from new, unnest($2) c, generate_series($3, $4 - interval '1 hour', interval '1 hour') h",
    )
    .bind(Uuid::now_v7())
    .bind(courts)
    .bind(manila(from).to_sqlx())
    .bind(manila(to).to_sqlx())
    .execute(&kit.admin)
    .await
    .expect("block");
}
