//! Proof in time, late proof, and files that are no pictures.

use std::io::Cursor;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use futures_util::FutureExt;
use image::{GrayImage, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{block, held, hold_from, link, player, refusal};
use crate::public::picture_line::{LARGE, ORDINARY, line_of};
use crate::testkit::{As, Kit};

const NINE: &[&str] = &["2027-03-03 21:00"];
const REFERENCE: &str = "5021 334 771209";

/// A made-up receipt.
fn screenshot(format: ImageFormat) -> Vec<u8> {
    let picture = RgbImage::from_fn(360, 640, |x, y| {
        Rgb([(x / 30 * 20) as u8, (y / 40 * 15) as u8, 90])
    });
    let mut file = Cursor::new(Vec::new());
    picture.write_to(&mut file, format).expect("a picture");
    file.into_inner()
}

fn texts(fields: &[(&str, &str)]) -> Vec<u8> {
    let part = |(name, value): &(&str, &str)| {
        format!("--edge\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
    };
    fields.iter().map(part).collect::<String>().into_bytes()
}

fn form(method: &str, reference: &str, picture: &[u8]) -> Vec<u8> {
    let mut body = texts(&[("method", method), ("reference_number", reference)]);
    // What a browser says about a file is never believed.
    body.extend(
        b"--edge\r\nContent-Disposition: form-data; name=\"picture\"; filename=\"proof.jpg\"\r\n",
    );
    body.extend(b"Content-Type: image/jpeg\r\n\r\n");
    body.extend(picture);
    body.extend(b"\r\n--edge--\r\n");
    body
}

async fn send(kit: &Kit, who: &As, once: Uuid, body: Vec<u8>) -> (StatusCode, Value) {
    let request = kit
        .request(Method::POST, "/api/booking/proof", who, once)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=edge")
        .body(Body::from(body))
        .expect("request");
    let (status, answer) = kit.raw(request).await;
    (status, serde_json::from_slice(&answer).expect("JSON"))
}

/// Sends a good proof.
pub async fn prove(kit: &Kit, who: &As) -> (StatusCode, Value) {
    let body = form("gcash", REFERENCE, &screenshot(ImageFormat::Png));
    send(kit, who, Uuid::now_v7(), body).await
}

async fn proven(kit: &Kit, who: &As) -> Value {
    let (status, booking) = prove(kit, who).await;
    assert_eq!(status, StatusCode::OK, "{booking}");
    booking
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_14_proof_in_time(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let ana = link(&held(&kit, 1, 2, NINE).await);
    kit.at("2027-03-03 19:14:59");
    let booking = proven(&kit, &ana).await;
    assert_eq!(booking["state"], "to_check");
    assert_eq!(booking["takes_proof"], false);
    assert_eq!(booking["hold_ends_at"], Value::Null);
    let proof = json!({"method": "gcash", "reference_number": REFERENCE, "sent_at": "2027-03-03T11:14:59Z"});
    assert_eq!(booking["proof"], proof);

    kit.at("2027-03-03 19:20:00");
    let leo = player(&kit, 2, 2, NINE);
    let refused = hold_from(&kit, "198.51.100.2", &leo).await;
    assert_eq!(refusal(&refused), (409, "taken"));

    let payment = "select count(*) from payment where method = 'gcash' and reference_key = '5021334771209'
        and amount_due = 400 and arrived_on = '2027-03-03' and decision is null and length(file_hash) = 32
        and length(picture_print) > 0";
    assert_eq!(kit.count(payment).await, 1);
    let letter =
        "select count(*) from email where kind = 'checking' and to_address = 'p1@example.com'
        and data->>'why' = 'sent'";
    assert_eq!(kit.count(letter).await, 1);
    let log = "select count(*) from activity_log where action = 'proof.sent' and who = 'player'";
    assert_eq!(kit.count(log).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_15_late_proof_hours_free(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let mia = link(&held(&kit, 2, 3, NINE).await);
    kit.at("2027-03-03 19:17:00");
    let booking = proven(&kit, &ana).await;
    assert_eq!(booking["state"], "to_check");
    assert_eq!(booking["slot"]["court"], "Court 2");
    // The waiting time counts from here.
    assert_eq!(booking["proof"]["sent_at"], "2027-03-03T11:17:00Z");
    // The same after the hold was tidied up.
    crate::bookings::sweep(&kit.app).await.expect("sweep");
    assert_eq!(proven(&kit, &mia).await["state"], "to_check");
    let hours = "select count(*) from court_hour h join booking b on b.id = h.booking_id and b.court_id = h.court_id
        where b.state = 'to_check'";
    assert_eq!(kit.count(hours).await, 2);
    assert_eq!(kit.count("select count(*) from to_settle").await, 0);
}

/// The 15 minutes end while the proof waits for its turn. Nobody took the hours, so they are still hers.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_15_the_hold_ends_while_the_proof_waits(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let ana = link(&held(&kit, 1, 2, NINE).await);
    kit.at("2027-03-03 19:14:59");
    let lock = "select id from booking for update";
    let request = vec![prove(&kit, &ana).boxed_local()];
    let until = "2027-03-03 19:15:00";
    let answers = kit.behind_a_lock(lock, until, request).await;
    assert_eq!(answers[0].0, StatusCode::OK, "{}", answers[0].1);
    assert_eq!(answers[0].1["state"], "to_check");
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_16_late_proof_hours_gone(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let ana = link(&held(&kit, 1, 2, NINE).await);
    kit.at("2027-03-03 19:16:00");
    let leo = link(&held(&kit, 2, 2, NINE).await);
    kit.at("2027-03-03 19:17:00");
    let booking = proven(&kit, &ana).await;
    assert_eq!(booking["state"], "no_court");
    assert_eq!(booking["to_settle"], "400.00");
    assert_eq!(booking["takes_proof"], false);
    let (_, still) = kit.get("/api/booking", &leo).await;
    assert_eq!(still["state"], "held");
    let hers = "select count(*) from to_settle s join booking b on b.id = s.booking_id
        where s.why = 'slot_gone' and s.amount = 400 and s.closed_at is null and b.name = 'Player 1'";
    assert_eq!(kit.count(hers).await, 1);
    let his = "select count(*) from court_hour h join booking b on b.id = h.booking_id where b.name = 'Player 2'";
    assert_eq!(kit.count(his).await, 1);
    let letter =
        "select count(*) from email where kind = 'checking' and data->>'why' = 'slot_gone'";
    assert_eq!(kit.count(letter).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_17_late_proof_play_has_started(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:50:00");
    let ana = link(&held(&kit, 1, 2, &["2027-03-03 19:00"]).await);
    kit.at("2027-03-03 19:06:00");
    let booking = proven(&kit, &ana).await;
    assert_eq!(booking["state"], "no_court");
    assert_eq!(booking["to_settle"], "400.00");
    let gone = "select count(*) from to_settle where why = 'slot_gone' and amount = 400 and closed_at is null";
    assert_eq!(kit.count(gone).await, 1);
    assert_eq!(kit.count("select count(*) from court_hour").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_hold_that_a_block_ended_has_lost_its_hours(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let leo = link(&held(&kit, 2, 3, NINE).await);
    // What the counter does to unpaid holds under a block (GV-30). The block on court 3 is removed again.
    sqlx::raw_sql(
        "delete from court_hour; update booking set state = 'ran_out', closed_by_venue = true",
    )
    .execute(&kit.admin)
    .await
    .expect("ended");
    block(&kit, &[2], NINE[0], "2027-03-03 22:00").await;
    kit.at("2027-03-01 09:05:00");
    let (_, booking) = kit.get("/api/booking", &ana).await;
    assert_eq!(booking["state"], "ran_out");
    assert_eq!(booking["closed_by_venue"], true);
    assert_eq!(booking["takes_proof"], true);
    // Five minutes after the hold, but the hours are gone.
    assert_eq!(proven(&kit, &ana).await["state"], "no_court");
    let booking = proven(&kit, &leo).await;
    assert_eq!(booking["state"], "to_check");
    assert_eq!(booking["closed_by_venue"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_11_two_late_proofs_at_the_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let mut late = Vec::new();
    for court in 1..=5 {
        late.push(link(&held(&kit, court as usize, court, NINE).await));
    }
    kit.at("2027-03-03 19:17:00");
    let all = futures_util::future::join_all(late.iter().map(|who| prove(&kit, who))).await;
    for (status, booking) in all {
        assert_eq!(status, StatusCode::OK, "{booking}");
        assert_eq!(booking["state"], "to_check");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_10_exactly_one_proof_is_stored(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let whole = form("maya", REFERENCE, &screenshot(ImageFormat::Jpeg));
    let once = Uuid::now_v7();
    // The connection drops in the middle of the picture.
    let half = whole[..whole.len() / 2].to_vec();
    let broken = send(&kit, &ana, once, half).await;
    assert_eq!(refusal(&broken), (400, "check_fields"));
    assert_eq!(kit.count("select count(*) from payment").await, 0);
    // She presses "Send proof" again, and twice at that.
    let (one, two) = tokio::join!(
        send(&kit, &ana, once, whole.clone()),
        send(&kit, &ana, once, whole.clone())
    );
    assert_eq!(one.0, StatusCode::OK, "{}", one.1);
    assert_eq!(one, two);
    // From another tab.
    let other = send(&kit, &ana, Uuid::now_v7(), whole).await;
    assert_eq!(refusal(&other), (409, "already_sent"));
    for rows in [
        "select count(*) from payment",
        "select count(*) from screenshot",
        "select count(*) from email",
        "select count(*) from activity_log",
    ] {
        assert_eq!(kit.count(rows).await, 1, "{rows}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_proof_does_not_wait_forever_for_its_turn(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let body = form("gcash", REFERENCE, &screenshot(ImageFormat::Png));
    let once = Uuid::now_v7();
    // Four other pictures are open, and there are no more places.
    let places = ORDINARY.try_acquire_many(4).expect("all places");
    assert!(ORDINARY.try_acquire().is_err());
    let busy = send(&kit, &ana, once, body.clone()).await;
    assert_eq!(refusal(&busy), (503, "busy"));
    assert_eq!(kit.count("select count(*) from payment").await, 0);
    drop(places);
    let (status, booking) = send(&kit, &ana, once, body).await;
    assert_eq!(status, StatusCode::OK, "{booking}");
    assert_eq!(booking["state"], "to_check");
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_wrong_field_of_a_proof_is_named(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let answer = send(&kit, &ana, Uuid::now_v7(), form("cash", "12", b"")).await;
    assert_eq!(refusal(&answer), (400, "check_fields"));
    let fields = answer.1["fields"].as_object().expect("fields");
    let names: Vec<_> = fields.keys().collect();
    assert_eq!(names, ["method", "picture", "reference_number"]);
    let (_, booking) = kit.get("/api/booking", &ana).await;
    assert_eq!(booking["state"], "held", "she can try again");
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_18_only_pictures_are_taken_and_each_is_made_anew(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let program = [b"MZ\x90\x00".as_slice(), &[0; 4000]].concat();
    let fifty_mb = vec![0xff; 50 * 1024 * 1024];
    let mut bomb = Cursor::new(Vec::new());
    let huge = GrayImage::new(8000, 5001);
    huge.write_to(&mut bomb, ImageFormat::Png).expect("a bomb");
    let bomb = bomb.into_inner();
    assert!(bomb.len() < 1024 * 1024, "{} bytes", bomb.len());
    for (file, sentence) in [
        (&program, pictures::PictureError::NotAPicture),
        (&fifty_mb, pictures::PictureError::TooManyBytes),
        (&bomb, pictures::PictureError::TooManyPixels),
    ] {
        let body = form("gcash", REFERENCE, file);
        let answer = send(&kit, &ana, Uuid::now_v7(), body).await;
        assert_eq!(refusal(&answer), (400, "check_fields"));
        let fields = json!({"picture": sentence.to_string()});
        assert_eq!(answer.1["fields"], fields);
    }
    assert_eq!(kit.count("select count(*) from payment").await, 0);

    // A photo that says where it was taken.
    let photo = screenshot(ImageFormat::Jpeg);
    let place = b"Exif\0\0GPS 14.5547 N 121.0244 E";
    let length = (place.len() as u16 + 2).to_be_bytes();
    let tagged = [&photo[..2], &[0xff, 0xe1], &length, place, &photo[2..]].concat();
    let body = form("gcash", REFERENCE, &tagged);
    let (status, answer) = send(&kit, &ana, Uuid::now_v7(), body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let saved: Vec<u8> = sqlx::query_scalar("select bytes from screenshot")
        .fetch_one(&kit.admin)
        .await
        .expect("a screenshot");
    assert!(image::load_from_memory(&saved).is_ok());
    let holds = |what: &[u8]| saved.windows(what.len()).any(|w| w == what);
    assert!(!holds(b"Exif") && !holds(b"GPS") && !holds(b"14.5547"));
}

/// Large files and many files from somewhere else do not hold up a screenshot.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_a_screenshot_does_not_wait_for_large_files_or_for_those_of_one_connection(
    db: PgPool,
) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let _large = LARGE.try_acquire().expect("the only place for a large one");
    let other = Some([198, 51, 100, 9].into());
    let _other = line_of(other).lock_owned().await;
    // Ana's own next one waits for the one before.
    let hers = Some([203, 0, 113, 7].into());
    let first = line_of(hers).lock_owned().await;
    assert_eq!(refusal(&prove(&kit, &ana).await), (503, "busy"));
    drop(first);
    let mut file = Cursor::new(Vec::new());
    let sheet = GrayImage::new(4_000, 3_300);
    sheet
        .write_to(&mut file, ImageFormat::Png)
        .expect("a picture");
    let large = form("gcash", REFERENCE, file.get_ref());
    let busy = send(&kit, &ana, Uuid::now_v7(), large).await;
    assert_eq!(
        refusal(&busy),
        (503, "busy"),
        "a large one has no place left"
    );
    assert_eq!(prove(&kit, &ana).await.0, StatusCode::OK);
}

/// Opening a picture costs the most. A proof with a wrong field, or with a file that is no picture, takes no turn.
#[sqlx::test(migrations = "../../migrations")]
async fn a_proof_that_is_refused_anyway_does_not_take_a_turn(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let _places = ORDINARY.try_acquire_many(4).expect("all places");
    let picture = screenshot(ImageFormat::Png);
    for (body, wrong) in [
        (form("gcash", "12", &picture), "reference_number"),
        (form("cash", REFERENCE, &picture), "method"),
        (form("gcash", REFERENCE, b"a letter"), "picture"),
    ] {
        let answer = send(&kit, &ana, Uuid::now_v7(), body).await;
        assert_eq!(refusal(&answer), (400, "check_fields"), "{wrong}");
        let fields = answer.1["fields"].as_object().expect("fields");
        assert_eq!(fields.keys().collect::<Vec<_>>(), [wrong]);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_own_price_or_state_in_a_proof_is_ignored(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = link(&held(&kit, 1, 2, NINE).await);
    let mut body = texts(&[
        ("decision", "approved"),
        ("state", "confirmed"),
        ("amount_due", "1.00"),
        ("amount_arrived", "400.00"),
        ("role", "owner"),
    ]);
    body.extend(form("gcash", REFERENCE, &screenshot(ImageFormat::Png)));
    let (status, booking) = send(&kit, &ana, Uuid::now_v7(), body).await;
    assert_eq!(status, StatusCode::OK, "{booking}");
    assert_eq!(booking["state"], "to_check");
    assert_eq!(booking["amounts"]["total"], "400.00");
    let saved = "select count(*) from payment
                 where decision is null and amount_arrived is null and amount_due = 400";
    assert_eq!(kit.count(saved).await, 1);
}

/// The three steps of the scenario. What stands behind each of them has tests of its own.
#[sqlx::test(migrations = "../../migrations")]
async fn sc_11_someone_pokes_around(db: PgPool) {
    let kit = Kit::venue(db).await;
    let hers = link(&held(&kit, 1, 2, NINE).await);
    proven(&kit, &hers).await;
    let payment: Uuid = sqlx::query_scalar("select payment_id from screenshot")
        .fetch_one(&kit.admin)
        .await
        .expect("a screenshot");
    let As::Link(text) = &hers else {
        panic!("a link")
    };
    let (code, secret) = text.split_once('.').expect("code and secret");
    let other = if secret.starts_with('A') { 'B' } else { 'A' };
    let edited = As::Link(format!("{code}.{other}{}", &secret[1..]));
    let picture = |id: Uuid| format!("/api/staff/payments/{id}/picture");
    for (path, who) in [
        ("/api/booking".to_owned(), &edited),
        (picture(payment), &As::Player),
        (picture(payment), &edited),
        (picture(Uuid::now_v7()), &As::Player),
    ] {
        let answer = kit.get(&path, who).await;
        let nothing = json!({"code": "not_found", "message": "Not found"});
        assert_eq!(answer, (StatusCode::NOT_FOUND, nothing), "{path}");
    }

    let mia = link(&held(&kit, 2, 3, NINE).await);
    let program = [b"MZ\x90\x00".as_slice(), &[0; 4000]].concat();
    for file in [program, vec![0xff; 50 * 1024 * 1024]] {
        let body = form("gcash", REFERENCE, &file);
        let answer = send(&kit, &mia, Uuid::now_v7(), body).await;
        assert_eq!(refusal(&answer), (400, "check_fields"));
    }

    let mut taken = 0;
    for n in 0..20 {
        let hour = format!("2027-03-04 {}:00", 10 + n / 5);
        let form = player(&kit, 10 + n, n as i32 % 5 + 1, &[&hour]);
        if hold_from(&kit, "192.0.2.1", &form).await.0 == StatusCode::OK {
            taken += 1;
        }
    }
    assert_eq!(taken, 6, "of 20 courts without paying");
}
