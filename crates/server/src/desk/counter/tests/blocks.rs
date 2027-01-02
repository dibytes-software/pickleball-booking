//! Rain and repairs: what a block takes, and who gets what for it.

use axum::body::Body;
use axum::http::{Method, header};
use futures_util::FutureExt;
use futures_util::future::{join_all, join3};

use super::*;

pub(super) fn area(courts: &[i32], from: &str, to: &str) -> Value {
    json!({"court_ids": courts, "starts_at": manila(from), "ends_at": manila(to)})
}

async fn look_at(kit: &Kit, who: &As, area: &Value) -> Value {
    let (status, hits) = kit.post("/api/staff/blocks/look", who, area.clone()).await;
    assert_eq!(status, StatusCode::OK, "{hits}");
    hits
}

async fn save(kit: &Kit, who: &As, area: &Value, seen: &Value) -> (StatusCode, Value) {
    let mut form = area.clone();
    form["reason"] = json!("rain");
    form["seen"] = seen.clone();
    kit.post("/api/staff/blocks", who, form).await
}

/// Looks, and then blocks what it saw.
pub(super) async fn block(kit: &Kit, who: &As, area: &Value) -> Value {
    let seen = look_at(kit, who, area).await["seen"].clone();
    let (status, block) = save(kit, who, area, &seen).await;
    assert_eq!(status, StatusCode::OK, "{block}");
    block
}

/// State, starts of the hours it has, and amounts that wait on To settle.
async fn standing(kit: &Kit, who: &As, code: &str) -> (String, usize, Vec<String>) {
    let r = look(kit, who, code).await;
    let text = |v: &Value| v.as_str().expect("text").to_owned();
    let entries = r["to_settle"].as_array().expect("entries").iter();
    let open = entries.filter(|e| e["closed"].is_null() && e["why"] == "closed_court");
    let hours = r["booking"]["slot"]["hours"].as_array().expect("hours");
    let amounts = open.map(|e| text(&e["amount"])).collect();
    (text(&r["booking"]["state"]), hours.len(), amounts)
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_28_blocked_court(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let ben = kit.sign_in("Ben").await;
    let rain = area(&[1, 2, 3, 4], "2027-03-03 18:00", "2027-03-03 23:00");
    let made = block(&kit, &ben, &rain).await;
    assert_eq!(
        (&made["reason"], &made["by"]),
        (&json!("rain"), &json!("Ben"))
    );
    assert!(!hold(&kit, 1, "2027-03-03 19:00").await, "Court 1");
    assert!(hold(&kit, 5, "2027-03-03 19:00").await, "Court 5");
    assert!(hold(&kit, 1, "2027-03-03 17:00").await, "before the rain");
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_idempotent_retry_of_a_block(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    let mut form = area(&[1, 2], "2027-03-03 19:00", "2027-03-03 21:00");
    form["seen"] = look_at(&kit, &ben, &form).await["seen"].clone();
    form["reason"] = json!("rain");
    let key = Uuid::now_v7();
    let send = || kit.send(Method::POST, "/api/staff/blocks", &ben, key, form.clone());
    let answers = join_all((0..8).map(|_| send())).await;
    assert_eq!(answers[0].0, StatusCode::OK, "{}", answers[0].1);
    assert!(answers.iter().all(|answer| *answer == answers[0]));
    for rows in [
        "select count(*) from block",
        "select count(*) from to_settle",
        "select count(*) from email where kind = 'closed_court'",
        "select count(*) from activity_log where action = 'block.made'",
        "select count(*) from activity_log where action = 'court.closed'",
    ] {
        assert_eq!(kit.count(rows).await, 1, "{rows}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_30_a_block_over_existing_bookings(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let seven_to_nine = ["2027-03-03 19:00", "2027-03-03 20:00"];
    let (nine, ten) = (["2027-03-03 21:00"], ["2027-03-03 22:00"]);
    let ana = booked(&kit, "confirmed", "Ana", 2, &seven_to_nine, None).await;
    let leo = booked(&kit, "confirmed", "Leo", 2, &nine, None).await;
    let mia = booked(&kit, "to_check", "Mia", 2, &ten, None).await;
    let ramon = booked(&kit, "held", "Ramon", 3, &nine, None).await;
    let ben = kit.sign_in("Ben").await;

    let from_eight = area(&[3, 2], "2027-03-03 20:00", "2027-03-03 23:00");
    let shown = look_at(&kit, &ben, &from_eight).await;
    let hits = shown["hits"].as_array().expect("hits");
    let hits: Vec<_> = hits
        .iter()
        .map(|h| (&h["booking"]["name"], &h["hours_lost"], &h["to_settle"]))
        .collect();
    let (one, all, nothing) = (json!(1), json!("400.00"), json!("0.00"));
    assert_eq!(
        hits,
        [
            (&json!("Ana"), &one, &all),
            (&json!("Leo"), &one, &all),
            (&json!("Ramon"), &one, &nothing),
            (&json!("Mia"), &one, &all),
        ]
    );
    assert_eq!(shown["total"], "1200.00");
    let blocked = "select count(*) from court_hour where block_id is not null";
    assert_eq!(kit.count(blocked).await, 0, "a look changes nothing");

    block(&kit, &ben, &from_eight).await;
    assert_eq!(kit.count(blocked).await, 6);
    let left = "select count(*) from court_hour where booking_id is not null";
    assert_eq!(kit.count(left).await, 1);
    let on_the_list = || vec!["400.00".to_owned()];
    let expected = ("confirmed".to_owned(), 1, on_the_list());
    assert_eq!(standing(&kit, &ben, &ana).await, expected);
    for code in [&leo, &mia] {
        let expected = ("no_court".to_owned(), 1, on_the_list());
        assert_eq!(standing(&kit, &ben, code).await, expected);
    }
    let expected = ("ran_out".to_owned(), 1, vec![]);
    assert_eq!(standing(&kit, &ben, &ramon).await, expected);
    // Pages say from this that the venue closed the court.
    let closed =
        "select count(*) from booking where closed_by_venue and name in ('Leo', 'Mia', 'Ramon')";
    assert_eq!(kit.count(closed).await, 3);
    let told =
        "select count(*) from email where kind = 'closed_court' and data->>'reason' = 'rain'";
    assert_eq!(kit.count(told).await, 3);

    // The QR code stays good for the hour that is left.
    kit.at("2027-03-03 18:52:00");
    let ben = kit.sign_in("Ben").await;
    let scan = json!({"code": ana});
    let (_, door) = kit.post("/api/staff/check-in", &ben, scan).await;
    assert_eq!(door["sentence"], "Court 2, 7 to 8 PM, Ana, paid");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_24_look_first_then_smaller_or_gone(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let ben = kit.sign_in("Ben").await;
    let rain = area(&[1, 2], "2027-03-03 18:00", "2027-03-03 23:00");
    let seen = look_at(&kit, &ben, &rain).await["seen"].clone();
    let leo = booked(&kit, "confirmed", "Leo", 2, &["2027-03-03 21:00"], None).await;
    let (status, answer) = save(&kit, &ben, &rain, &seen).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("hits_changed"))
    );
    assert_eq!(answer["data"]["hits"][0]["booking"]["name"], "Leo");
    assert_eq!(kit.count("select count(*) from block").await, 0);
    let (status, made) = save(&kit, &ben, &rain, &answer["data"]["seen"]).await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let told = look(&kit, &ben, &leo).await["history"][0].clone();
    assert_eq!(
        told["sentence"],
        "Court closed: hours Wed 3 Mar, 9 to 10 PM, booking from confirmed to no court, to settle ₱400.00"
    );
    assert_eq!(told["reason"], "rain");

    let path = format!("/api/staff/blocks/{}", made["id"].as_str().expect("id"));
    let change = |area: Value| {
        let (kit, ben, path) = (&kit, &ben, &path);
        async move { kit.send(Method::PUT, path, ben, Uuid::now_v7(), area).await }
    };
    let (status, answer) = change(area(&[1, 2, 3], "2027-03-03 18:00", "2027-03-03 23:00")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::BAD_REQUEST, &json!("bigger"))
    );
    let (status, answer) = change(area(&[1], "2027-03-03 18:00", "2027-03-03 20:00")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (_, list) = kit.get("/api/staff/blocks", &ben).await;
    assert_eq!(list, json!({"rows": [answer], "next": null}));
    assert_eq!(kit.get(&path, &ben).await, (StatusCode::OK, answer));
    assert_eq!(
        kit.get(&path, &As::Player).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(kit.count("select count(*) from court_hour").await, 2);
    assert!(
        hold(&kit, 2, "2027-03-03 18:00").await,
        "a court that is out of it"
    );
    assert!(!hold(&kit, 1, "2027-03-03 19:00").await, "still blocked");

    let remove = || kit.send(Method::DELETE, &path, &ben, Uuid::now_v7(), Value::Null);
    assert_eq!(remove().await.0, StatusCode::NO_CONTENT);
    assert_eq!(remove().await.0, StatusCode::CONFLICT);
    assert!(hold(&kit, 1, "2027-03-03 19:00").await, "free again");
    let (_, list) = kit.get("/api/staff/blocks", &ben).await;
    assert_eq!(list["rows"], json!([]));
    assert_eq!(kit.get(&path, &ben).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        standing(&kit, &ben, &leo).await.0,
        "no_court",
        "it does not come back"
    );
}

/// The page of a block asks for it by its id, however many come before it.
#[sqlx::test(migrations = "../../migrations")]
async fn a_block_is_found_behind_50_others_until_it_is_over(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let ben = kit.sign_in("Ben").await;
    let late = area(&[1], "2027-03-09 18:00", "2027-03-09 19:00");
    let late = block(&kit, &ben, &late).await;
    sqlx::query(
        "insert into block (id, court_ids, starts_at, ends_at, reason, made_at, made_by)
         select gen_random_uuid(), court_ids, starts_at - interval '1 day', ends_at, reason, made_at, made_by
         from block, generate_series(1, 50)",
    )
    .execute(&kit.admin)
    .await
    .expect("50 more");
    let (_, first) = kit.get("/api/staff/blocks", &ben).await;
    let rows = first["rows"].as_array().expect("rows");
    assert!(rows.len() == 50 && !rows.contains(&late));
    let path = format!("/api/staff/blocks/{}", late["id"].as_str().expect("id"));
    assert_eq!(kit.get(&path, &ben).await, (StatusCode::OK, late));
    kit.at("2027-03-09 19:00:00");
    let ben = kit.sign_in("Ben").await;
    assert_eq!(kit.get(&path, &ben).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_block_that_makes_no_sense_is_refused(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let (six, seven) = ("2027-03-03 18:00", "2027-03-03 19:00");
    for (area, field) in [
        (area(&[], six, seven), "court_ids"),
        (area(&[9], six, seven), "court_ids"),
        (area(&[1], six, six), "ends_at"),
        (area(&[1], six, "2027-03-03 18:30"), "ends_at"),
        (area(&[1], six, "2029-03-03 18:00"), "ends_at"),
        (area(&[1], "2027-03-03 18:15", seven), "starts_at"),
        (area(&[1], "2027-03-03 17:00", seven), "starts_at"),
    ] {
        let (status, answer) = kit.post("/api/staff/blocks/look", &ben, area).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(answer["fields"][field].is_string(), "{field}: {answer}");
    }
    // The hour that is running can be closed.
    look_at(&kit, &ben, &area(&[1], six, seven)).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_blocks_over_one_hour_free_it_together(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let ben = kit.sign_in("Ben").await;
    let first = area(&[1], "2027-03-03 18:00", "2027-03-03 20:00");
    let second = area(&[1], "2027-03-03 19:00", "2027-03-03 21:00");
    let (first, second) = (
        block(&kit, &ben, &first).await,
        block(&kit, &ben, &second).await,
    );
    let remove = |block: Value| {
        let (kit, ben) = (&kit, &ben);
        async move {
            let path = format!("/api/staff/blocks/{}", block["id"].as_str().expect("id"));
            kit.send(Method::DELETE, &path, ben, Uuid::now_v7(), Value::Null)
                .await
        }
    };
    assert_eq!(remove(first).await.0, StatusCode::NO_CONTENT);
    assert!(hold(&kit, 1, "2027-03-03 18:00").await);
    assert!(
        !hold(&kit, 1, "2027-03-03 19:00").await,
        "the second block has it"
    );
    assert_eq!(remove(second).await.0, StatusCode::NO_CONTENT);
    assert!(hold(&kit, 1, "2027-03-03 19:00").await);
}

/// A payment to check that loses only a part waits on with the hours that are left. Rain can also stop play that is
/// running, and then the money of both payments goes on the list.
#[sqlx::test(migrations = "../../migrations")]
async fn the_rest_stays_and_every_payment_is_settled(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let hours = ["2027-03-03 19:00", "2027-03-03 20:00"];
    let senior = Some(DiscountKind::Senior);
    let mia = booked(&kit, "to_check", "Mia", 2, &hours, senior).await;
    let ramon = booked(&kit, "confirmed", "Ramon", 3, &hours[..1], senior).await;
    kit.at("2027-03-03 18:55:00");
    let ben = kit.sign_in("Ben").await;
    let cash = json!({"method": "cash"});
    let (status, _) = act(&kit, &ben, &ramon, "no-card", cash).await;
    assert_eq!(status, StatusCode::OK);

    kit.at("2027-03-03 19:10:00");
    let rain = area(&[2, 3], "2027-03-03 19:00", "2027-03-03 20:00");
    block(&kit, &ben, &rain).await;
    // Two hours were 571.43 with the discount, one is 285.71.
    let expected = ("to_check".to_owned(), 1, vec!["285.72".to_owned()]);
    assert_eq!(standing(&kit, &ben, &mia).await, expected);
    // Without her card she pays for the hour that is left, not for both.
    let id = sqlx::query_scalar("select id from booking where code = $1").bind(&mia);
    let id = id.fetch_one(&kit.admin).await.expect("Mia");
    let mut db = kit.app.db.acquire().await.expect("db");
    let paid = bookings::paid_for(&mut db, id).await.expect("amounts");
    let without = rules::to_pay_without_card(&paid);
    assert_eq!(format!("{} {without}", paid.total), "285.71 114.29");
    let both = vec!["285.71".to_owned(), "114.29".to_owned()];
    let (state, _, mut amounts) = standing(&kit, &ben, &ramon).await;
    amounts.sort_by(|a, b| b.cmp(a));
    assert_eq!((state, amounts), ("no_court".to_owned(), both));

    // The other hour goes too: now all of it is on the list, and there is no court.
    kit.at("2027-03-03 19:40:00");
    let rain = area(&[2], "2027-03-03 20:00", "2027-03-03 21:00");
    block(&kit, &ben, &rain).await;
    let (state, _, amounts) = standing(&kit, &ben, &mia).await;
    assert_eq!(
        (state.as_str(), amounts),
        ("no_court", vec!["285.72".into(), "285.71".into()])
    );
}

/// Player number `n` asks for this hour as the page does, from a connection of their own.
async fn online(kit: &Kit, n: i32, court: i32, hour: &str) -> (StatusCode, Value) {
    let mut form = kit.ana(&[hour]);
    form["court_id"] = json!(court);
    form["email"] = json!(format!("p{n}@example.com"));
    form["mobile"] = json!(format!("0918{n:07}"));
    let request = kit
        .request(Method::POST, "/api/bookings", &As::Player, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-real-ip", format!("198.51.{}.{}", n / 4, n % 4))
        .body(Body::from(form.to_string()));
    let (status, answer) = kit.raw(request.expect("request")).await;
    (status, serde_json::from_slice(&answer).expect("JSON"))
}

/// A hold, a walk-in and a block want the same hour at the same moment. One of them gets it, and the others are told.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_race_for_court(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 05:10:00");
    let ben = kit.sign_in("Ben").await;
    let (mut held, mut sold, mut closed) = (0, 0, 0);
    for round in 0..51 {
        let (court, hour) = (round / 17 + 1, 6 + round % 17);
        let from = format!("2027-03-03 {hour:02}:00");
        let to = format!("2027-03-03 {hour:02}:59:59");
        let to = manila(&to) + jiff::SignedDuration::from_secs(1);
        let area = json!({"court_ids": [court], "starts_at": manila(&from), "ends_at": to});
        let seen = look_at(&kit, &ben, &area).await["seen"].clone();
        let form = json!({
            "court_id": court, "hours": [manila(&from)], "name": "Leo", "method": "cash",
        });
        let walk_in = || kit.post("/api/staff/walk-ins", &ben, form.clone());
        let (holds, sales, (status, answer)) = join3(
            join_all((0..4).map(|n| online(&kit, round * 4 + n, court, &from))),
            join_all((0..4).map(|_| walk_in())),
            save(&kit, &ben, &area, &seen),
        )
        .await;
        let worked = |all: &[(StatusCode, Value)]| all.iter().filter(|(s, _)| *s == 200).count();
        let (got, paid) = (worked(&holds), worked(&sales));
        let blocked = usize::from(status == StatusCode::OK);
        assert_eq!(
            got + paid + blocked,
            1,
            "round {round}: {holds:?} {sales:?} {answer}"
        );
        let all = holds.iter().chain(&sales);
        for (status, answer) in all.filter(|(s, _)| *s != StatusCode::OK) {
            assert_eq!(
                (status, &answer["code"]),
                (&StatusCode::CONFLICT, &json!("taken"))
            );
        }
        if blocked == 0 {
            assert_eq!(
                (status, &answer["code"]),
                (StatusCode::CONFLICT, &json!("hits_changed"))
            );
        }
        (held, sold, closed) = (held + got, sold + paid, closed + blocked);
    }
    assert_eq!(held + sold + closed, 51);
    assert_eq!(kit.count("select count(*) from court_hour").await, 51);
    assert_eq!(
        kit.count("select count(*) from booking").await,
        (held + sold) as i64
    );
}

/// The booking moves into an hour whose hold ran out, and a block wants the hour it has. Whoever is first, both get an
/// answer, and the hour of the hold is free for them.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_race_for_court_move_against_block(db: PgPool) {
    let kit = Kit::venue(db).await;
    for round in 0..10 {
        let (today, day) = (2 + round, 3 + round);
        let hour = format!("2027-03-{day:02} 19:00");
        let to = format!("2027-03-{day:02} 20:00");
        kit.at(&format!("2027-03-{today:02} 09:00:00"));
        let ana = booked(&kit, "confirmed", "Ana", 2, &[&hour], None).await;
        assert!(hold(&kit, 3, &hour).await);
        let later = format!("2027-03-{today:02} 09:30:00");
        kit.at(&later);
        let ben = kit.sign_in("Ben").await;
        let area = area(&[2], &hour, &to);
        let seen = look_at(&kit, &ben, &area).await["seen"].clone();
        let place = json!({"court_id": 3, "hours": [manila(&hour)]});
        let moving = act(&kit, &ben, &ana, "move", place).boxed_local();
        let closing = save(&kit, &ben, &area, &seen).boxed_local();
        let (both, moving, closing) = if round % 2 == 0 {
            (vec![moving, closing], 0, 1)
        } else {
            (vec![closing, moving], 1, 0)
        };
        let lock = "select id from booking where name = 'Carla' and state = 'held' for update";
        let answers = kit.behind_a_lock(lock, &later, both).await;
        // Before the block or after it: the place on court 3 is free, so the move works.
        let (status, answer) = &answers[moving];
        assert_eq!(*status, StatusCode::OK, "round {round}: {answer}");
        // The block works, or it finds that Ana is gone.
        let (status, answer) = &answers[closing];
        let changed = answer["code"] == "hits_changed";
        assert!(
            *status == StatusCode::OK || changed,
            "round {round}: {answer}"
        );
    }
}

/// 7 PM comes while the block waits for another one, and the hour from 6 to 7 is over.
#[sqlx::test(migrations = "../../migrations")]
async fn a_block_reads_the_clock_when_its_turn_comes(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:59:59");
    let ben = kit.sign_in("Ben").await;
    let area = area(&[1], "2027-03-03 18:00", "2027-03-03 20:00");
    let seen = look_at(&kit, &ben, &area).await["seen"].clone();
    let lock = "lock table block in share row exclusive mode";
    let request = vec![save(&kit, &ben, &area, &seen).boxed_local()];
    let answers = kit
        .behind_a_lock(lock, "2027-03-03 19:00:00", request)
        .await;
    assert_eq!(answers[0].0, StatusCode::BAD_REQUEST, "{}", answers[0].1);
    assert_eq!(
        answers[0].1["fields"]["starts_at"],
        "This hour has already ended"
    );
}

/// The payments on the newest invoice of a booking.
async fn money_received(kit: &Kit, code: &str) -> Vec<String> {
    sqlx::query_scalar(
        "select array(select p->>'amount' from jsonb_array_elements(d.content->'payments') p)
         from sales_document d join booking b on b.id = d.booking_id
         where b.code = $1 and d.kind = 'invoice' order by d.number desc limit 1",
    )
    .bind(code)
    .fetch_one(&kit.admin)
    .await
    .expect("an invoice")
}

/// An invoice that follows a refund lists the money the venue kept, not all that ever came in.
#[sqlx::test(migrations = "../../migrations")]
async fn a_later_invoice_lists_what_was_kept(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    let hours = ["2027-03-03 19:00", "2027-03-03 20:00"];
    let senior = Some(DiscountKind::Senior);
    let ramon = booked(&kit, "confirmed", "Ramon", 2, &hours, senior).await;
    let ana = booked(&kit, "confirmed", "Ana", 3, &hours, None).await;
    let ben = kit.sign_in("Ben").await;
    block(&kit, &ben, &area(&[2, 3], hours[1], "2027-03-03 21:00")).await;
    let refund = |code: &str, amount: &str| {
        let (kit, ben, code) = (&kit, &ben, code.to_owned());
        let back = json!({
            "to_settle_id": null, "amount": amount, "method": "cash", "reference_number": null,
            "refunded_on": "2027-03-03", "reason": "The second hour was closed",
        });
        async move {
            let (status, r) = act(kit, ben, &code, "refund", back).await;
            assert_eq!(status, StatusCode::OK, "{r}");
        }
    };
    refund(&ramon, "285.72").await;
    refund(&ana, "400.00").await;
    let (status, r) = act(&kit, &ben, &ramon, "no-card", json!({"method": "cash"})).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["amounts"]["total"], "400.00");
    assert_eq!(money_received(&kit, &ramon).await, ["285.71", "114.29"]);

    let carla = kit.sign_in("Carla").await;
    let name = json!({"name": "Ana Cruz", "company": null, "reason": "The name was wrong"});
    let (status, r) = act(&kit, &carla, &ana, "correct-invoice", name.clone()).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(money_received(&kit, &ana).await, ["400.00"]);
    // The first payment went back in full, so only the difference from the door is left.
    refund(&ramon, "285.71").await;
    let (status, r) = act(&kit, &carla, &ramon, "correct-invoice", name).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(money_received(&kit, &ramon).await, ["114.29"]);
}
