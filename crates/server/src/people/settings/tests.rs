//! Settings, the first day, the log, privacy and the clean-up, over the real addresses.

use std::io::Cursor;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use jiff_sqlx::ToSqlx;
use rules::{Channel, input};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::bookings::{self, Made, New};
use crate::testkit::{As, Kit, manila};

mod changes;
mod keeping;
mod people;

/// A new system in which only Carla, the owner, can sign in.
async fn first_day(db: PgPool) -> (Kit, As) {
    let kit = Kit::empty(db).await;
    sqlx::query(
        "insert into staff (name, email, email_key, role, created_at)
         values ('Carla', 'carla@example.com', 'carla@example.com', 'owner', '2027-03-01T00:00:00Z')",
    )
    .execute(&kit.admin)
    .await
    .expect("owner");
    let carla = kit.sign_in("Carla").await;
    (kit, carla)
}

/// A change that works. Gives all settings.
async fn change(kit: &Kit, who: &As, method: Method, path: &str, body: Value) -> Value {
    let (status, answer) = kit.send(method, path, who, Uuid::now_v7(), body).await;
    assert_eq!(status, StatusCode::OK, "{path}: {answer}");
    answer
}

/// A request of Carla with a fresh second step. A backup code is the shortest way to one.
async fn with_code(
    kit: &Kit,
    carla: &As,
    method: Method,
    path: &str,
    body: Value,
) -> (StatusCode, Value) {
    let code = Uuid::now_v7().simple().to_string().to_uppercase();
    sqlx::query("insert into backup_code (staff_id, code_hash) select id, $1 from staff where name = 'Carla'")
        .bind(auth::hash(&code))
        .execute(&kit.admin)
        .await
        .expect("code");
    let request = kit
        .request(method, path, carla, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .header("second-step", code)
        .body(Body::from(body.to_string()));
    let (status, answer) = kit.raw(request.expect("request")).await;
    (status, serde_json::from_slice(&answer).expect("JSON"))
}

/// The first column of a question to the database.
async fn texts(kit: &Kit, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql)
        .fetch_all(&kit.admin)
        .await
        .expect("rows")
}

/// The same price for the hours from `opens` to `closes`, and none for the others.
fn day_of_prices(price: &str, opens: usize, closes: usize) -> Vec<Value> {
    let open = |hour| (opens..closes).contains(&hour);
    (0..24)
        .map(|hour| open(hour).then_some(price).into())
        .collect()
}

/// The details of the test venue, still without a photo.
fn details(certificate: Value) -> Value {
    json!({
        "trade_name": "Test Courts", "registered_name": "Test Courts Inc.",
        "registered_address": "1 Sample Street, Makati City", "tin": "123-456-789", "branch_code": "00000",
        "public_address": "1 Sample Street, Makati City", "phone": "0917 000 0000", "email": "desk@example.com",
        "how_to_complain": "Write to desk@example.com or call us.", "photo_id": null,
        "certificate_picture_id": certificate,
    })
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x / 9 * 40) as u8, (y / 7 * 30) as u8, (x * y / 50) as u8])
    });
    let mut file = Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .expect("a picture");
    file.into_inner()
}

async fn add_picture(
    kit: &Kit,
    who: &As,
    picture_use: &str,
    picture: &[u8],
) -> (StatusCode, Value) {
    let start = format!(
        "--edge\r\nContent-Disposition: form-data; name=\"use\"\r\n\r\n{picture_use}\r\n\
         --edge\r\nContent-Disposition: form-data; name=\"picture\"; filename=\"a.png\"\r\n\r\n"
    );
    let body = [start.as_bytes(), picture, b"\r\n--edge--\r\n"].concat();
    let path = "/api/staff/settings/pictures";
    let request = kit
        .request(Method::POST, path, who, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=edge")
        .body(Body::from(body));
    let (status, answer) = kit.raw(request.expect("request")).await;
    (status, serde_json::from_slice(&answer).expect("JSON"))
}

/// A booking of one hour that got this far at this moment: "held", "rejected" or "confirmed". From "rejected" on it
/// has a payment with a screenshot.
async fn booked(kit: &Kit, name: &str, court: i32, hour: &str, state: &str) -> Made {
    let now = kit.app.clock.now();
    let mobile = if name == "Ana" {
        "0917 123 4567"
    } else {
        "0918 765 4321"
    };
    let email = format!("{}@example.com", name.to_lowercase());
    let new = New {
        state: "held",
        channel: Channel::Online,
        court: Some(court),
        hours: vec![manila(hour)],
        name: name.to_owned(),
        email: Some(input::email(&email).expect("email")),
        mobile: Some(input::mobile(mobile).expect("mobile")),
        company: None,
        discount: None,
        card_seen: false,
        made_by: None,
    };
    let mut tx = kit.app.db.begin().await.expect("begin");
    let made = bookings::make(&mut tx, now, &new).await.expect("made");
    let made = made.expect("a free court");
    if state != "held" {
        sqlx::query(
            "with paid as (
               insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, amount_arrived,
                 arrived_on, sent_at, file_hash, picture_print, decision, decided_by, decided_at, reject_reason)
               select $1, $2, 'gcash', 'GC 77', 'GC77', $3, case when $4 then $3 end, $5, $6, '\\x01', '\\x02',
                 case when $4 then 'approved' else 'rejected' end, id, $6, case when $4 then null else 'no_money' end
               from staff where name = 'Ben' returning id)
             insert into screenshot (payment_id, mime, bytes) select id, 'image/jpeg', '\\x03' from paid",
        )
        .bind(Uuid::now_v7())
        .bind(made.id)
        .bind(made.total)
        .bind(state == "confirmed")
        .bind(rules::day_of(now).to_sqlx())
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await
        .expect("payment");
    }
    if state == "confirmed" {
        let sold = bookings::confirm(&mut tx, now, made.id).await;
        sold.expect("confirmed");
    }
    if state == "rejected" {
        sqlx::query("update booking set state = 'rejected' where id = $1")
            .bind(made.id)
            .execute(&mut *tx)
            .await
            .expect("rejected");
        let freed = bookings::free_hours(&mut tx, made.id).await;
        freed.expect("free hours");
    }
    tx.commit().await.expect("commit");
    made
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_59_every_list_of_a_new_system_is_empty(db: PgPool) {
    let (kit, carla) = first_day(db).await;
    let (status, settings) = kit.get("/api/staff/settings", &carla).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["venue"], Value::Null);
    assert_eq!(settings["open"], json!(false));
    for list in ["courts", "opening_hours", "marked_dates", "accounts"] {
        assert_eq!(settings[list], json!([]), "{list}");
    }
    let nothing = vec![Value::Null; 24];
    assert_eq!(
        settings["prices"],
        json!({"weekday": nothing, "weekend": nothing})
    );
    assert_eq!(
        settings["setup_missing"],
        json!([
            "venue",
            "certificate",
            "courts",
            "opening_hours",
            "prices",
            "accounts",
            "staff"
        ])
    );
    let (_, log) = kit.get("/api/staff/log", &carla).await;
    assert_eq!(log, json!({"rows": [], "next": null}));
    super::clean_up(&kit.app).await.expect("clean-up");
    let (_, log) = kit.get("/api/staff/log", &carla).await;
    assert_eq!(log["rows"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_owner_sees_every_setting_and_a_clerk_none(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in("Carla").await;
    let (status, settings) = kit.get("/api/staff/settings", &carla).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["open"], json!(true));
    assert_eq!(settings["setup_missing"], json!([]));
    assert_eq!(settings["venue"]["trade_name"], json!("Test Courts"));
    assert_eq!(
        settings["courts"][1],
        json!({"id": 2, "name": "Court 2", "active": true})
    );
    assert_eq!(
        settings["opening_hours"][0],
        json!({"weekday": 1, "opens": 6, "closes": 23})
    );
    assert_eq!(settings["prices"]["weekday"][5], Value::Null);
    assert_eq!(settings["prices"]["weekday"][19], json!("400.00"));
    assert_eq!(settings["prices"]["weekend"][19], json!("450.00"));
    assert_eq!(settings["accounts"][2]["bank_name"], json!("Sample Bank"));
    let (ben, carlas) = (&settings["staff"][0], &settings["staff"][2]);
    assert_eq!(ben["name"], json!("Ben"));
    assert_eq!(ben["invited"], json!(false));
    assert_eq!(ben["last_seen_at"], Value::Null);
    assert_eq!(carlas["last_seen_at"], json!("2027-03-01T01:00:00Z"));

    let ben = kit.sign_in("Ben").await;
    let (status, refused) = kit.get("/api/staff/settings", &ben).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(refused["code"], json!("not_allowed"));
}
