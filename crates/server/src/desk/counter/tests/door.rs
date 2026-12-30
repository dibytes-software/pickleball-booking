//! Who came, and who did not.

use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn gv_48_did_not_come(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let hours = ["2027-03-03 19:00"];
    let code = booked(&kit, "confirmed", "Ana", 2, &hours, None).await;

    kit.at("2027-03-03 18:59:00");
    let ben = kit.sign_in("Ben").await;
    let before = look(&kit, &ben, &code).await;
    let (status, answer) = act(&kit, &ben, &code, "missed", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["message"], "Play has not started yet.");

    kit.at("2027-03-03 19:20:00");
    let (status, r) = act(&kit, &ben, &code, "missed", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["missed_at"], "2027-03-03T11:20:00Z");
    assert_eq!(r["booking"]["state"], "confirmed");
    let noted = &r["history"][0];
    assert_eq!(
        (&noted["who"], &noted["at"]),
        (&json!("Ben"), &json!("2027-03-03T11:20:00Z"))
    );
    assert_eq!(noted["sentence"], "Marked \"Did not come\"");
    assert_eq!(r["payments"], before["payments"]);
    assert_eq!(r["documents"], before["documents"]);
    assert_eq!(r["amounts"], before["amounts"]);

    let (status, r) = act(&kit, &ben, &code, "undo-missed", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["missed_at"], Value::Null);
    assert_eq!(r["booking"]["state"], "confirmed");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_29_marked_and_undone_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let waiting = booked(&kit, "to_check", "Leo", 3, &["2027-03-03 19:00"], None).await;
    kit.at("2027-03-03 19:20:00");
    let ben = kit.sign_in("Ben").await;

    let mine = look(&kit, &ben, &code).await["may"].clone();
    assert!(mine.as_array().expect("may").contains(&json!("missed")));
    let (status, _) = act(&kit, &ben, &waiting, "missed", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "a payment to check");
    let (status, _) = act(&kit, &ben, &code, "undo-missed", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "nothing to undo");

    // The same request twice has one effect and one answer.
    let (key, path) = (Uuid::now_v7(), format!("/api/staff/bookings/{code}/missed"));
    let send = || kit.send(axum::http::Method::POST, &path, &ben, key, Value::Null);
    let (first, again) = (send().await, send().await);
    assert_eq!(first.0, StatusCode::OK);
    assert_eq!(first, again);
    let entries = "select count(*) from activity_log where action = 'missed.noted'";
    assert_eq!(kit.count(entries).await, 1);
    let may = look(&kit, &ben, &code).await["may"].clone();
    assert!(may.as_array().expect("may").contains(&json!("undo_missed")));
}
