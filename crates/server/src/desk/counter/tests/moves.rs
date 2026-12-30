//! A new court or time, also for a booking that lost its court.

use super::*;

const THREE: &str = "2027-03-03 15:00";
const SATURDAY: &str = "2027-03-06 19:00";

async fn move_to(
    kit: &Kit,
    who: &As,
    code: &str,
    court: i32,
    hours: &[&str],
) -> (StatusCode, Value) {
    let hours: Vec<_> = hours.iter().map(|hour| manila(hour)).collect();
    let place = json!({"court_id": court, "hours": hours});
    act(kit, who, code, "move", place).await
}

async fn scan(kit: &Kit, who: &As, code: &str) -> String {
    let form = json!({"code": code});
    let (_, answer) = kit.post("/api/staff/check-in", who, form).await;
    answer["sentence"].as_str().expect("sentence").to_owned()
}

async fn qr(kit: &Kit) -> String {
    sqlx::query_scalar("select token from door_code where replaced_at is null")
        .fetch_one(&kit.admin)
        .await
        .expect("door code")
}

/// Ben closes these courts from one full hour to another.
async fn rain(kit: &Kit, ben: &As, courts: &[i32], from: &str, to: &str) {
    let mut form = json!({"court_ids": courts, "starts_at": manila(from), "ends_at": manila(to)});
    let (_, hits) = kit.post("/api/staff/blocks/look", ben, form.clone()).await;
    form["seen"] = hits["seen"].clone();
    form["reason"] = json!("rain");
    let (status, answer) = kit.post("/api/staff/blocks", ben, form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_49_move(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 10:00:00");
    let ana = booked(&kit, "confirmed", "Ana", 2, &[THREE], None).await;
    let old = qr(&kit).await;
    let ben = kit.sign_in("Ben").await;
    let before = look(&kit, &ben, &ana).await;
    assert_eq!(before["amounts"]["total"], "300.00");

    // Taken: refused, and the old place stays.
    assert!(hold(&kit, 2, SATURDAY).await);
    let (status, answer) = move_to(&kit, &ben, &ana, 2, &[SATURDAY]).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("taken"))
    );
    assert_eq!(answer["data"]["day"], "2027-03-06");
    assert_eq!(look(&kit, &ben, &ana).await["booking"], before["booking"]);
    assert_eq!(qr(&kit).await, old);
    assert!(!hold(&kit, 2, THREE).await, "still Ana's");

    let (status, r) = move_to(&kit, &ben, &ana, 3, &[SATURDAY]).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["state"], "confirmed");
    assert_eq!(r["booking"]["slot"]["court"], "Court 3");
    assert_eq!(r["booking"]["slot"]["day"], "2027-03-06");
    assert_eq!(
        r["booking"]["slot"]["hours"],
        json!(["2027-03-06T11:00:00Z"])
    );
    // Nothing more to pay.
    assert_eq!(r["amounts"], before["amounts"]);
    assert_eq!(r["payments"], before["payments"]);
    assert_eq!(r["documents"], before["documents"]);
    assert_eq!(r["emails"][1]["kind"], "new_time");
    assert_eq!(
        r["history"][0]["sentence"],
        "Booking moved: court from Court 2 to Court 3, hours from Wed 3 Mar, 3 to 4 PM to Sat 6 Mar, 7 to 8 PM"
    );
    assert!(hold(&kit, 2, THREE).await, "the old place is free");

    kit.at("2027-03-06 18:50:00");
    let ben = kit.sign_in("Ben").await;
    assert_eq!(scan(&kit, &ben, &old).await, "This code was replaced");
    let new = qr(&kit).await;
    assert_eq!(
        scan(&kit, &ben, &new).await,
        "Court 3, 7 to 8 PM, Ana, paid"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_50_a_new_time_after_a_closed_court(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let seven = "2027-03-03 19:00";
    let ana = booked(&kit, "confirmed", "Ana", 2, &[seven], None).await;
    let ben = kit.sign_in("Ben").await;
    rain(&kit, &ben, &[2], "2027-03-03 18:00", "2027-03-03 23:00").await;
    let r = look(&kit, &ben, &ana).await;
    assert_eq!(r["booking"]["state"], "no_court");
    assert_eq!(r["to_settle"][0]["amount"], "400.00");

    let (status, r) = move_to(&kit, &ben, &ana, 1, &[SATURDAY]).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["state"], "confirmed");
    assert_eq!(r["to_settle"][0]["closed"]["how"], "new_time");
    assert_eq!(r["to_settle"][0]["closed"]["by"], "Ben");
    assert_eq!(r["amounts"]["total"], "400.00");
    let open = "select count(*) from booking where closed_by_venue";
    assert_eq!(kit.count(open).await, 0);
    // Once settled there is nothing to give a second time.
    let (status, r) = move_to(&kit, &ben, &ana, 1, &[SATURDAY]).await;
    assert_eq!(status, StatusCode::CONFLICT, "{r}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_32_the_same_number_of_hours(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let (seven, eight, nine) = ("2027-03-03 19:00", "2027-03-03 20:00", "2027-03-03 21:00");
    let ana = booked(&kit, "confirmed", "Ana", 2, &[seven, eight], None).await;
    let leo = booked(&kit, "to_check", "Leo", 3, &[seven], None).await;
    let ben = kit.sign_in("Ben").await;
    assert_eq!(look(&kit, &ben, &ana).await["hours_to_move"], 2);
    assert_eq!(look(&kit, &ben, &leo).await["hours_to_move"], Value::Null);
    let (status, answer) = move_to(&kit, &ben, &ana, 2, &[nine]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        answer["message"],
        "The new time needs the same number of hours"
    );
    let (status, _) = move_to(&kit, &ben, &ana, 2, &[seven, eight]).await;
    assert_eq!(status, StatusCode::CONFLICT, "the place it has");
    let (status, _) = move_to(&kit, &ben, &leo, 4, &[seven]).await;
    assert_eq!(status, StatusCode::CONFLICT, "a payment to check");

    // One hour later on the same court: it overlaps its own place.
    let (status, r) = move_to(&kit, &ben, &ana, 2, &[nine, eight]).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let hours = json!(["2027-03-03T12:00:00Z", "2027-03-03T13:00:00Z"]);
    assert_eq!(r["booking"]["slot"]["hours"], hours);
    assert!(hold(&kit, 2, seven).await);
    assert!(!hold(&kit, 2, eight).await);

    kit.at("2027-03-03 19:55:00");
    let ben = kit.sign_in("Ben").await;
    assert_eq!(
        scan(&kit, &ben, &ana).await,
        "Court 2, 8 to 10 PM, Ana, paid"
    );
    let (status, _) = move_to(&kit, &ben, &ana, 4, &[eight, nine]).await;
    assert_eq!(status, StatusCode::CONFLICT, "checked in");
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_bookings_that_want_each_others_place_both_get_an_answer(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 10:00:00");
    let ana = booked(&kit, "confirmed", "Ana", 1, &[THREE], None).await;
    let leo = booked(&kit, "confirmed", "Leo", 2, &[THREE], None).await;
    let ben = kit.sign_in("Ben").await;
    for _ in 0..5 {
        let (one, other) = futures_util::future::join(
            move_to(&kit, &ben, &ana, 2, &[THREE]),
            move_to(&kit, &ben, &leo, 1, &[THREE]),
        )
        .await;
        assert_eq!(
            (&one.1["code"], &other.1["code"]),
            (&json!("taken"), &json!("taken"))
        );
    }
}

/// A block took one of two hours. The new time is for both, because both are paid for.
#[sqlx::test(migrations = "../../migrations")]
async fn a_booking_that_lost_a_part_moves_as_a_whole(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 14:00:00");
    let hours = [THREE, "2027-03-03 16:00"];
    let ana = booked(&kit, "confirmed", "Ana", 2, &hours, None).await;
    let ben = kit.sign_in("Ben").await;
    rain(&kit, &ben, &[2], "2027-03-03 16:00", "2027-03-03 23:00").await;
    let r = look(&kit, &ben, &ana).await;
    assert_eq!(r["to_settle"][0]["amount"], "400.00");
    assert_eq!(
        r["booking"]["slot"]["hours"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(r["hours_to_move"], 2);
    let (status, _) = move_to(&kit, &ben, &ana, 1, &[SATURDAY]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "one hour for two");
    let both = [SATURDAY, "2027-03-06 20:00"];
    let (status, r) = move_to(&kit, &ben, &ana, 1, &both).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(
        r["booking"]["slot"]["hours"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(r["amounts"]["total"], "700.00");
    assert_eq!(r["to_settle"][0]["closed"]["how"], "new_time");
    let lines = "select count(*) from booking_line where lost_at is null and court_id = 1";
    assert_eq!(kit.count(lines).await, 2);
    assert_eq!(kit.count("select count(*) from booking_line").await, 2);
    assert_eq!(
        kit.count("select sum(price)::bigint from booking_line")
            .await,
        700
    );
}

/// Nobody has looked at the money of a late proof yet. The new time keeps the court while somebody does.
#[sqlx::test(migrations = "../../migrations")]
async fn a_late_proof_with_a_new_time_is_still_to_check(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let ana = booked(&kit, "to_check", "Ana", 2, &["2027-03-03 19:00"], None).await;
    sqlx::raw_sql(
        "delete from court_hour; update booking set state = 'no_court';
         insert into to_settle (id, booking_id, payment_id, why, amount, created_at)
         select gen_random_uuid(), booking_id, id, 'slot_gone', amount_due, sent_at from payment",
    )
    .execute(&kit.admin)
    .await
    .expect("a late proof");
    let ben = kit.sign_in("Ben").await;
    let (status, r) = move_to(&kit, &ben, &ana, 1, &[SATURDAY]).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["state"], "to_check");
    assert_eq!(r["to_settle"][0]["closed"]["how"], "new_time");
    assert_eq!(r["emails"][0]["kind"], "checking");
    assert_eq!(kit.count("select count(*) from door_code").await, 0);
    assert!(!hold(&kit, 1, SATURDAY).await, "it is Ana's");
}
