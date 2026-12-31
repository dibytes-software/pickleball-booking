//! The private page of a booking, and those who try to open someone else's.

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use super::proofs::prove;
use super::{held, link, refusal};
use crate::testkit::{As, Kit};
use crate::{App, bookings, sales, website};

const SEVEN: &[&str] = &["2027-03-03 19:00"];

/// What an approval leaves behind.
async fn approve(kit: &Kit, code: &Value) {
    let now = kit.app.clock.now();
    let mut tx = kit.app.db.begin().await.expect("begin");
    let code = code.as_str().expect("a code");
    let id = bookings::lock(&mut tx, code).await.expect("booking");
    sqlx::query(
        "update payment set decision = 'approved', decided_at = $2, amount_arrived = amount_due where booking_id = $1",
    )
    .bind(id)
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await
    .expect("decision");
    bookings::confirm(&mut tx, now, id).await.expect("confirm");
    tx.commit().await.expect("commit");
}

/// The answer to a plain question: status, type of the content, how long it may be kept, and the content.
async fn fetch(kit: &Kit, path: &str, who: &As) -> (StatusCode, String, String, Vec<u8>) {
    let request = kit
        .request(Method::GET, path, who, Uuid::now_v7())
        .body(Body::empty())
        .expect("request");
    let response = website(kit.app.clone())
        .oneshot(request)
        .await
        .expect("answer");
    let header = |name: header::HeaderName| {
        let value = response.headers().get(name);
        value.map_or("", |v| v.to_str().expect("text")).to_owned()
    };
    let (kind, keep) = (header(header::CONTENT_TYPE), header(header::CACHE_CONTROL));
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    (status, kind, keep, body.expect("body").to_vec())
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_12_private_booking_page(db: PgPool) {
    let kit = Kit::venue(db).await;
    let answer = held(&kit, 1, 2, SEVEN).await;
    let ana = link(&answer);
    let (_, booking) = kit.get("/api/booking", &ana).await;
    assert_eq!(booking, answer["booking"]);
    let accounts = booking["accounts"].as_array().expect("accounts");
    assert_eq!(accounts.len(), 3);
    assert_eq!(accounts[2]["bank_name"], "Sample Bank");
    assert_eq!(accounts[2]["account_number"], "0000 1111 22");
    assert_eq!(booking["has_qr"], false);
    let qr = kit.get("/api/booking/qr.png", &ana).await;
    assert_eq!(refusal(&qr), (404, "not_found"));

    prove(&kit, &ana).await;
    approve(&kit, &booking["code"]).await;
    let (_, booking) = kit.get("/api/booking", &ana).await;
    assert_eq!(booking["state"], "confirmed");
    assert_eq!(booking["slot"]["court"], "Court 2");
    assert_eq!(booking["has_qr"], true);
    assert_eq!(booking["documents"][0]["kind"], "payment_receipt");
    assert_eq!(booking["documents"][0]["total"], "400.00");

    let (status, kind, keep, png) = fetch(&kit, "/api/booking/qr.png", &ana).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((kind.as_str(), keep.as_str()), ("image/png", "no-store"));
    let token: String = sqlx::query_scalar("select token from door_code")
        .fetch_one(&kit.admin)
        .await
        .expect("a code for the door");
    assert_eq!(png, papers::qr_png(&token));

    let id = booking["documents"][0]["id"].as_str().expect("a document");
    let path = format!("/api/booking/documents/{id}");
    // She may press the moment the approval shows, before the worker has saved the file.
    let early = fetch(&kit, &path, &ana).await;
    assert_eq!(early.0, StatusCode::OK);
    sales::make_files(&kit.app).await.expect("printed");
    let (status, kind, keep, pdf) = fetch(&kit, &path, &ana).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (kind.as_str(), keep.as_str()),
        ("application/pdf", "no-store")
    );
    let saved: Vec<u8> = sqlx::query_scalar("select pdf from document_file")
        .fetch_one(&kit.admin)
        .await
        .expect("a file");
    assert!(saved.starts_with(b"%PDF"));
    assert!(pdf == saved, "the player gets the saved file");
    assert!(early.3 == saved, "and the same bytes before it is saved");

    // A reversed approval takes the code for the door away.
    sqlx::query("update booking set state = 'to_check'")
        .execute(&kit.admin)
        .await
        .expect("reversed");
    let qr = kit.get("/api/booking/qr.png", &ana).await;
    assert_eq!(refusal(&qr), (404, "not_found"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rejected_player_reads_the_reason(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, SEVEN).await);
    prove(&kit, &ana).await;
    sqlx::raw_sql(
        "update booking set state = 'rejected';
         update payment set decision = 'rejected', decided_at = sent_at, reject_reason = 'no_money'",
    )
    .execute(&kit.admin)
    .await
    .expect("rejected");
    let (_, booking) = kit.get("/api/booking", &ana).await;
    assert_eq!(booking["state"], "rejected");
    assert_eq!(booking["reject_reason"], "The money did not arrive");
    assert_eq!(booking["takes_proof"], false);
    assert_eq!(booking["accounts"], json!([]));
    assert_eq!(booking["proof"]["method"], "gcash");
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_other_booking_opens_for_nobody(db: PgPool) {
    let kit = Kit::venue(db).await;
    let answer = held(&kit, 1, 2, SEVEN).await;
    let ana = link(&answer);
    let leo = link(&held(&kit, 2, 3, SEVEN).await);
    prove(&kit, &ana).await;
    approve(&kit, &answer["booking"]["code"]).await;
    sales::make_files(&kit.app).await.expect("printed");
    let (_, booking) = kit.get("/api/booking", &ana).await;
    let id = booking["documents"][0]["id"].as_str().expect("a document");
    let document = format!("/api/booking/documents/{id}");
    assert_eq!(fetch(&kit, &document, &ana).await.0, StatusCode::OK);
    assert_eq!(kit.get("/api/booking", &leo).await.0, StatusCode::OK);

    let (As::Link(hers), As::Link(his)) = (&ana, &leo) else {
        panic!("links");
    };
    let (code, rest) = hers.split_once('.').expect("two parts");
    let other_start = if rest.starts_with('A') { "B" } else { "A" };
    let (_, his_rest) = his.split_once('.').expect("two parts");
    let strangers = [
        As::Link(format!("{code}.{other_start}{}", &rest[1..])),
        As::Link(format!("{code}.{his_rest}")),
        As::Link(format!("{code}.")),
        As::Link(code.to_owned()),
        As::Player,
        // Staff have their own pages.
        kit.sign_in("Ben").await,
    ];
    let nothing = json!({"code": "not_found", "message": "Not found"});
    for who in &strangers {
        for path in ["/api/booking", "/api/booking/qr.png", &document] {
            let (status, answer) = kit.get(path, who).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert_eq!(answer, nothing, "{path}");
        }
        assert_eq!(
            prove(&kit, who).await,
            (StatusCode::NOT_FOUND, nothing.clone())
        );
    }
    // The screenshot opens for staff alone, not even for the link of the player who sent it.
    let payment: Uuid = sqlx::query_scalar("select payment_id from screenshot")
        .fetch_one(&kit.admin)
        .await
        .expect("a screenshot");
    let picture = format!("/api/staff/payments/{payment}/picture");
    let [others @ .., _ben] = &strangers;
    for who in others.iter().chain([&leo, &ana]) {
        let answer = kit.get(&picture, who).await;
        assert_eq!(answer, (StatusCode::NOT_FOUND, nothing.clone()));
    }
    // Leo with his own good link, asking for what is Ana's.
    for path in ["/api/booking/qr.png", &document] {
        let answer = kit.get(path, &leo).await;
        assert_eq!(answer, (StatusCode::NOT_FOUND, nothing.clone()), "{path}");
    }
    let (_, his) = kit.get("/api/booking", &leo).await;
    assert_eq!(his["name"], "Player 2");
    assert_eq!(his["state"], "held", "nobody's proof got through");
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_venues_own_pictures_are_public(db: PgPool) {
    let kit = Kit::venue(db).await;
    sqlx::raw_sql(
        "insert into picture (id, mime, bytes, width, height, made_at) values
           ('00000000-0000-7000-8000-000000000002', 'image/png', '\\x01', 1, 1, '2027-02-01T00:00:00Z'),
           ('00000000-0000-7000-8000-000000000003', 'image/png', '\\x02', 1, 1, '2027-02-01T00:00:00Z');
         update payment_account set qr_picture_id = '00000000-0000-7000-8000-000000000002' where method = 'gcash'",
    )
    .execute(&kit.admin)
    .await
    .expect("pictures");
    let path = |n: u8| format!("/api/pictures/00000000-0000-7000-8000-00000000000{n}");
    let (status, kind, keep, picture) = fetch(&kit, &path(2), &As::Player).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind, "image/png");
    assert_eq!(keep, "public, max-age=31536000, immutable");
    assert_eq!(picture, [1]);
    assert_eq!(fetch(&kit, &path(1), &As::Player).await.1, "image/webp");
    // Uploaded, but nothing points to it.
    let answer = kit.get(&path(3), &As::Player).await;
    assert_eq!(refusal(&answer), (404, "not_found"));

    let ana = link(&held(&kit, 1, 2, SEVEN).await);
    prove(&kit, &ana).await;
    let payment: Uuid = sqlx::query_scalar("select payment_id from screenshot")
        .fetch_one(&kit.admin)
        .await
        .expect("a screenshot");
    let path = format!("/api/pictures/{payment}");
    let answer = kit.get(&path, &As::Player).await;
    assert_eq!(refusal(&answer), (404, "not_found"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_59_a_booking_is_still_there_after_a_restart(db: PgPool) {
    let kit = Kit::venue(db).await;
    let answer = held(&kit, 1, 2, SEVEN).await;
    // A new program on the same database. Nothing of the old one's memory is left.
    let settings = kit.app.settings.as_ref().clone();
    let app = App::new(kit.app.db.clone(), settings, reqwest::Client::new());
    app.clock.freeze(kit.app.clock.now());
    let request = kit
        .request(Method::GET, "/api/booking", &link(&answer), Uuid::now_v7())
        .body(Body::empty())
        .expect("request");
    let response = website(app).oneshot(request).await.expect("answer");
    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    let booking: Value = serde_json::from_slice(&body.expect("body")).expect("JSON");
    assert_eq!(booking, answer["booking"]);
}
