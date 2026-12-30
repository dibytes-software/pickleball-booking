//! A screenshot shows somebody's wallet, so it opens for signed-in staff and nobody else.

use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, header};
use image::ImageFormat;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use super::decide::{file, receipt};
use super::{Proof, Waiting, proof};
use crate::testkit::{As, Kit};
use crate::{auth, website};

type Answer = (StatusCode, HeaderMap, Vec<u8>);

async fn open(kit: &Kit, who: &As, id: Uuid) -> Answer {
    let path = format!("/api/staff/payments/{id}/picture");
    let request = kit.request(Method::GET, &path, who, Uuid::now_v7());
    let request = request.body(Body::empty()).expect("request");
    let answer = website(kit.app.clone()).oneshot(request).await;
    let (parts, body) = answer.expect("answer").into_parts();
    let body = axum::body::to_bytes(body, usize::MAX).await.expect("body");
    (parts.status, parts.headers, body.to_vec())
}

/// Refused with 401, and nothing of a picture in the answer.
async fn assert_closed(kit: &Kit, who: &As, w: &Waiting, why: &str) {
    let (status, headers, body) = open(kit, who, w.payment).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{why}");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json", "{why}");
    assert!(image::guess_format(&body).is_err(), "{why}");
}

async fn with_picture(kit: &Kit, name: &str, court: i32, number: &str) -> Waiting {
    let sent = Proof {
        name,
        court,
        number,
        picture: Some(file(&receipt(number), ImageFormat::Png)),
        ..Default::default()
    };
    proof(kit, sent).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_18_a_screenshot_opens_only_for_signed_in_staff(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = with_picture(&kit, "Ana", 2, "1234567890123").await;
    assert_closed(&kit, &As::Player, &ana, "nobody is signed in").await;
    let made_up = As::Staff(auth::as_text(&auth::new_secret()));
    assert_closed(&kit, &made_up, &ana, "a session that never was").await;

    // Ana's own link opens her booking, and still not the picture she sent.
    let secret = auth::new_secret();
    sqlx::query!(
        "update booking set link_secret = $2 where id = $1",
        ana.booking,
        &secret[..]
    )
    .execute(&kit.admin)
    .await
    .expect("link");
    let link = As::Link(auth::link_text(&ana.code, &secret));
    assert_eq!(kit.get("/api/booking", &link).await.0, StatusCode::OK);
    assert_closed(&kit, &link, &ana, "the player's own link").await;

    let before = kit.sign_in("Ben").await;
    assert_eq!(open(&kit, &before, ana.payment).await.0, StatusCode::OK);
    let ben = kit.sign_in("Ben").await;
    assert_closed(&kit, &before, &ana, "replaced by a newer session").await;
    kit.at("2027-03-01 09:59:59");
    assert_eq!(open(&kit, &ben, ana.payment).await.0, StatusCode::OK);
    kit.at("2027-03-01 10:59:59");
    assert_closed(&kit, &ben, &ana, "ended after an hour without use").await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_18_a_payment_gives_its_own_picture_and_no_other(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let ana = with_picture(&kit, "Ana", 1, "1234567890123").await;
    let mia = with_picture(&kit, "Mia", 2, "9083164275510").await;
    let mut seen = Vec::new();
    for w in [&ana, &mia] {
        let (status, headers, body) = open(&kit, &ben, w.payment).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        let format = image::guess_format(&body).expect("a picture");
        assert_eq!(headers[header::CONTENT_TYPE], format.to_mime_type());
        let kept = sqlx::query_scalar!(
            "select bytes from screenshot where payment_id = $1",
            w.payment
        );
        let kept = kept.fetch_one(&kit.admin).await.expect("screenshot");
        assert!(body == kept, "the picture of {}", w.code);
        seen.push(body);
    }
    assert!(seen[0] != seen[1], "two different pictures");

    // Ramon's payment has no picture. Neither it nor an id of something else opens somebody's.
    let ramon = proof(
        &kit,
        Proof {
            name: "Ramon",
            court: 3,
            number: "5555 5555",
            ..Default::default()
        },
    )
    .await;
    for id in [ramon.payment, ana.booking, Uuid::now_v7()] {
        let (status, _, body) = open(&kit, &ben, id).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(image::guess_format(&body).is_err());
    }
}
