use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::testkit::{As, Kit};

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
