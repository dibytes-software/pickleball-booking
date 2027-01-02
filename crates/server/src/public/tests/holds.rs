//! Holding hours for 15 minutes.

use axum::http::{Method, StatusCode};
use futures_util::FutureExt;
use futures_util::future::join_all;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::proofs::prove;
use super::{block, held, hold_from, link, player, refusal, with};
use crate::testkit::{As, Kit, manila};

const NINE: &[&str] = &["2027-03-03 21:00"];

/// The state that the private page shows.
async fn state(kit: &Kit, link: &As) -> Value {
    let (status, booking) = kit.get("/api/booking", link).await;
    assert_eq!(status, StatusCode::OK, "{booking}");
    booking["state"].clone()
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_10_price_change(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = held(&kit, 1, 1, &["2027-03-03 19:00"]).await;
    assert_eq!(ana["booking"]["amounts"]["total"], "400.00");
    sqlx::query("update price set amount = 500 where day_type = 'weekday' and hour = 19")
        .execute(&kit.admin)
        .await
        .expect("new price");
    let (_, booking) = kit.get("/api/booking", &link(&ana)).await;
    assert_eq!(booking["amounts"]["total"], "400.00");
    let next = held(&kit, 2, 2, &["2027-03-03 19:00"]).await;
    assert_eq!(next["booking"]["amounts"]["total"], "500.00");
    let lines = "select sum(price)::bigint from booking_line";
    assert_eq!(kit.count(lines).await, 900);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_13_hold_ends_at_15_minutes(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:00:00");
    let ana = held(&kit, 1, 2, NINE).await;
    assert_eq!(ana["booking"]["state"], "held");
    assert_eq!(ana["booking"]["hold_ends_at"], "2027-03-03T11:15:00Z");

    kit.at("2027-03-03 19:14:59");
    let leo = player(&kit, 2, 2, NINE);
    let early = hold_from(&kit, "198.51.100.2", &leo).await;
    assert_eq!(refusal(&early), (409, "taken"));
    assert_eq!(state(&kit, &link(&ana)).await, "held");

    // Nobody has tidied up. The clock alone ends the hold.
    kit.at("2027-03-03 19:15:00");
    let (_, booking) = kit.get("/api/booking", &link(&ana)).await;
    assert_eq!(booking["state"], "ran_out");
    assert_eq!(booking["hold_ends_at"], Value::Null);
    assert_eq!(booking["takes_proof"], true);
    let leo = held(&kit, 2, 2, NINE).await;
    assert_eq!(state(&kit, &link(&leo)).await, "held");
    assert_eq!(state(&kit, &link(&ana)).await, "ran_out");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_18_last_moment_online(db: PgPool) {
    let kit = Kit::venue(db).await;
    let tonight = &["2027-03-03 19:00"];
    kit.at("2027-03-03 19:00:00");
    let form = player(&kit, 1, 1, tonight);
    let late = hold_from(&kit, "198.51.100.1", &form).await;
    assert_eq!(refusal(&late), (400, "hours"));
    assert_eq!(late.1["message"], "This hour has already started");
    kit.at("2027-03-03 18:59:59");
    held(&kit, 1, 1, tonight).await;
}

/// 7 PM comes while another tab with the same email has its turn.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_18_a_hold_reads_the_clock_when_its_turn_comes(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:59:59");
    let form = kit.ana(&["2027-03-03 19:00"]);
    let turn = "select pg_advisory_xact_lock(hashtextextended('hold email ana@example.com', 0))";
    let request = hold_from(&kit, "198.51.100.1", &form).boxed_local();
    let until = "2027-03-03 19:00:00";
    let answers = kit.behind_a_lock(turn, until, vec![request]).await;
    assert_eq!(refusal(&answers[0]), (400, "hours"), "{}", answers[0].1);
    assert_eq!(answers[0].1["message"], "This hour has already started");
}

/// The hours are refused, with this sentence, and nothing is kept.
async fn refused(kit: &Kit, hours: &[&str], sentence: &str) {
    let before = kit.count("select count(*) from booking").await;
    let form = player(kit, 99, 2, hours);
    let answer = hold_from(kit, "198.51.100.99", &form).await;
    assert_eq!(refusal(&answer), (400, "hours"), "{hours:?}");
    assert_eq!(answer.1["message"], sentence);
    let wish = json!({"hours": form["hours"], "discount": null});
    let quote = kit.post("/api/quote", &As::Player, wish).await;
    assert_eq!(refusal(&quote), (400, "hours"), "{hours:?}");
    assert_eq!(kit.count("select count(*) from booking").await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_19_how_far_ahead(db: PgPool) {
    let kit = Kit::venue(db).await;
    held(&kit, 1, 2, &["2027-03-31 19:00"]).await;
    let sentence = "You can book up to 30 days ahead";
    refused(&kit, &["2027-04-01 19:00"], sentence).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_20_length(db: PgPool) {
    let kit = Kit::venue(db).await;
    let five: Vec<_> = (17..22).map(|h| format!("2027-03-03 {h}:00")).collect();
    let five: Vec<_> = five.iter().map(String::as_str).collect();
    refused(&kit, &five, "A booking has at most 4 hours").await;
    let gap = ["2027-03-03 19:00", "2027-03-03 21:00"];
    refused(&kit, &gap, "Choose hours in a row").await;
    refused(&kit, &[], "Choose at least one hour").await;
    held(&kit, 1, 2, &five[..1]).await;
    // The order in the request does not matter.
    let four = [five[3], five[1], five[2], five[4]];
    let long = held(&kit, 2, 2, &four).await;
    let slot = &long["booking"]["slot"];
    assert_eq!(slot["starts_at"], "2027-03-03T10:00:00Z");
    assert_eq!(slot["ends_at"], "2027-03-03T14:00:00Z");
    assert_eq!(slot["hours"].as_array().expect("hours").len(), 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_21_closing_time(db: PgPool) {
    let kit = Kit::venue(db).await;
    held(&kit, 1, 2, &["2027-03-03 22:00"]).await;
    let late = ["2027-03-03 22:00", "2027-03-03 23:00"];
    refused(&kit, &late, "The venue is closed at that time").await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_22_unpaid_holds(db: PgPool) {
    let kit = Kit::venue(db).await;
    let home = "198.51.100.200";
    let ana = |hour: u8| kit.ana(&[&format!("2027-03-03 {hour}:00")]);
    let (status, first) = hold_from(&kit, home, &ana(17)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    kit.at("2027-03-01 09:05:00");
    let (status, _) = hold_from(&kit, home, &ana(18)).await;
    assert_eq!(status, StatusCode::OK);

    let same_email = json!({"email": "ANA@example.com", "mobile": "0918 000 0001"});
    let same_mobile = json!({"email": "other@example.com", "mobile": "+63 917 123 4567"});
    for same in [&same_email, &same_mobile] {
        let third = hold_from(&kit, "198.51.100.201", &with(ana(19), same.clone())).await;
        assert_eq!(refusal(&third), (409, "two_holds"), "{same}");
    }
    // Proof for the first makes room for one, and the end of the second for another.
    let (status, proof) = prove(&kit, &link(&first)).await;
    assert_eq!(status, StatusCode::OK, "{proof}");
    let third = hold_from(&kit, home, &with(ana(19), same_email.clone())).await;
    assert_eq!(third.0, StatusCode::OK, "{}", third.1);
    let fourth = hold_from(&kit, home, &with(ana(20), same_email.clone())).await;
    assert_eq!(refusal(&fourth), (409, "two_holds"));
    kit.at("2027-03-01 09:20:00");
    let fourth = hold_from(&kit, home, &with(ana(20), same_email)).await;
    assert_eq!(fourth.0, StatusCode::OK, "{}", fourth.1);

    // Six different players in one house. The seventh is refused, but not a player next door.
    for n in 1..=6 {
        let form = player(&kit, n, 5, &[&format!("2027-03-04 {}:00", 10 + n)]);
        let (status, answer) = hold_from(&kit, "198.51.100.202", &form).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    let seventh = player(&kit, 7, 5, &["2027-03-04 20:00"]);
    let refused = hold_from(&kit, "198.51.100.202", &seventh).await;
    assert_eq!(refusal(&refused), (429, "too_many"));
    let (status, answer) = hold_from(&kit, "198.51.100.203", &seventh).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_8_limits_also_hold_at_the_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    let hour = |h: usize| format!("2027-03-03 {}:00", 10 + h);
    // Ana in eight tabs, each for another hour and through another connection.
    let tabs = join_all((0..8).map(|n| {
        let form = kit.ana(&[&hour(n)]);
        let kit = &kit;
        async move { hold_from(kit, &format!("198.51.100.{n}"), &form).await }
    }))
    .await;
    let worked = |all: &[(StatusCode, Value)]| all.iter().filter(|(s, _)| *s == 200).count();
    assert_eq!(worked(&tabs), 2, "{tabs:?}");
    // Eight players in one house.
    let house = join_all((0..8).map(|n| {
        let form = player(&kit, n, 5, &[&hour(n)]);
        let kit = &kit;
        async move { hold_from(kit, "2001:db8:1:2::", &form).await }
    }))
    .await;
    assert_eq!(worked(&house), 6, "{house:?}");
    // Another address of the same IPv6 connection does not help.
    let form = player(&kit, 9, 4, &[&hour(9)]);
    let ninth = hold_from(&kit, "2001:db8:1:2:aaaa::9", &form).await;
    assert_eq!(refusal(&ninth), (429, "too_many"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_28_blocked_court(db: PgPool) {
    let kit = Kit::venue(db).await;
    let evening = ["2027-03-03 18:00", "2027-03-03 23:00"];
    block(&kit, &[1, 2, 3, 4], evening[0], evening[1]).await;
    let seven = &["2027-03-03 19:00"];
    let form = player(&kit, 1, 1, seven);
    let refused = hold_from(&kit, "198.51.100.1", &form).await;
    assert_eq!(refusal(&refused), (409, "taken"));
    let hours = refused.1["data"]["hours"].as_array().expect("free times");
    let free = hours
        .iter()
        .find(|h| h["starts_at"] == json!(manila(seven[0])));
    assert_eq!(free.expect("7 PM")["free_courts"], json!([5]));
    held(&kit, 1, 5, seven).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_2_any_court_picks_a_free_one(db: PgPool) {
    let kit = Kit::venue(db).await;
    let two = &["2027-03-03 19:00", "2027-03-03 20:00"];
    held(&kit, 1, 1, &two[1..]).await;
    let form = with(player(&kit, 2, 2, two), json!({"court_id": null}));
    let (status, answer) = hold_from(&kit, "198.51.100.2", &form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let slot = &answer["booking"]["slot"];
    assert_eq!(slot["court_id"], 2);
    assert_eq!(slot["court"], "Court 2");
    let lines = "select count(*) from booking_line where court_id = 2";
    assert_eq!(kit.count(lines).await, 2);
    // A court that does not exist, or that was just switched off.
    let form = with(form, json!({"court_id": 77}));
    let nowhere = hold_from(&kit, "198.51.100.2", &form).await;
    assert_eq!(refusal(&nowhere), (409, "taken"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_4_a_wrong_field_holds_nothing(db: PgPool) {
    let kit = Kit::venue(db).await;
    let changes = json!({"email": "ana@", "mobile": "12", "name": "A"});
    let form = with(kit.ana(NINE), changes);
    let answer = kit.post("/api/bookings", &As::Player, form).await;
    assert_eq!(refusal(&answer), (400, "check_fields"));
    let fields = answer.1["fields"].as_object().expect("fields");
    let email = "Type one whole email address, such as ana@example.com";
    assert_eq!(fields["email"], email);
    assert_eq!(
        fields.keys().collect::<Vec<_>>(),
        ["email", "mobile", "name"]
    );
    let nothing = kit.post("/api/bookings", &As::Player, json!({"hours": 5}));
    assert_eq!(refusal(&nothing.await), (400, "check_fields"));
    assert_eq!(kit.count("select count(*) from booking").await, 0);
    assert_eq!(kit.count("select count(*) from court_hour").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_5_a_double_tap_makes_one_hold(db: PgPool) {
    let kit = Kit::venue(db).await;
    let tap = Uuid::now_v7();
    let press = || {
        let form = kit.ana(NINE);
        kit.send(Method::POST, "/api/bookings", &As::Player, tap, form)
    };
    let (one, two) = tokio::join!(press(), press());
    assert_eq!(one.0, StatusCode::OK, "{}", one.1);
    assert_eq!(one, two);
    kit.at("2027-03-01 09:01:00");
    assert_eq!(press().await, one, "also a minute later");
    assert_eq!(kit.count("select count(*) from booking").await, 1);
    let form = with(kit.ana(NINE), json!({"name": "Somebody Else"}));
    let other = kit.send(Method::POST, "/api/bookings", &As::Player, tap, form);
    assert_eq!(refusal(&other.await), (409, "other_request"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_13_a_legal_discount_needs_its_number(db: PgPool) {
    let kit = Kit::venue(db).await;
    let hours = &["2027-03-03 19:00"];
    let senior = |number: &str| {
        let discount = json!({"kind": "senior", "id_number": number});
        with(player(&kit, 1, 3, hours), json!({"discount": discount}))
    };
    let without = hold_from(&kit, "198.51.100.1", &senior("")).await;
    assert_eq!(refusal(&without), (400, "check_fields"));
    let sentence = "Type the ID number on the card, 3 to 40 letters, digits and dashes";
    assert_eq!(without.1["fields"]["discount.id_number"], sentence);
    let (status, ramon) = hold_from(&kit, "198.51.100.1", &senior("SC-12345")).await;
    assert_eq!(status, StatusCode::OK, "{ramon}");
    assert_eq!(ramon["booking"]["amounts"]["total"], "285.71");
    assert_eq!(ramon["booking"]["amounts"]["vat"], "0.00");
    assert_eq!(ramon["booking"]["discount_kind"], "senior");
    let saved =
        "select count(*) from booking where discount_id_number = 'SC-12345' and total = 285.71";
    assert_eq!(kit.count(saved).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_14_invoice_in_a_companys_name(db: PgPool) {
    let kit = Kit::venue(db).await;
    let company = json!({"name": "Sample Trading Corp.", "address": "2 Sample Street, Pasig City"});
    let form = with(kit.ana(NINE), json!({ "company": company }));
    let answer = kit.post("/api/bookings", &As::Player, form.clone()).await;
    assert_eq!(refusal(&answer), (400, "check_fields"));
    let fields = json!({"company.tin": "Type the TIN, 9 to 14 digits"});
    assert_eq!(answer.1["fields"], fields);

    let company = with(company, json!({"tin": "123-456-789-000"}));
    let discount = json!({"kind": "pwd", "id_number": "PWD-1"});
    let both = with(form, json!({"company": company, "discount": discount}));
    let answer = kit.post("/api/bookings", &As::Player, both.clone()).await;
    let sentence = "Choose a company name or a legal discount, not both";
    assert_eq!(answer.1["fields"], json!({ "company": sentence }));

    let form = with(both, json!({"discount": null}));
    let (status, answer) = kit.post("/api/bookings", &As::Player, form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let saved = "select count(*) from booking where company_name = 'Sample Trading Corp.'
                   and company_address = '2 Sample Street, Pasig City' and company_tin = '123456789000'";
    assert_eq!(kit.count(saved).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_own_price_or_state_is_ignored(db: PgPool) {
    let kit = Kit::venue(db).await;
    let sent = json!({
        "amounts": {"total": "1.00"}, "total": "1.00", "price": "1.00", "state": "confirmed", "channel": "counter",
        "role": "owner", "code": "AAA-AAA", "hold_ends_at": "2030-01-01T00:00:00Z",
    });
    let form = with(kit.ana(&["2027-03-03 19:00"]), sent);
    let (status, answer) = kit.post("/api/bookings", &As::Player, form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["state"], "held");
    assert_eq!(answer["booking"]["amounts"]["total"], "400.00");
    assert_eq!(answer["booking"]["hold_ends_at"], "2027-03-01T01:15:00Z");
    assert_ne!(answer["booking"]["code"], "AAA-AAA");
    let saved =
        "select count(*) from booking where total = 400 and channel = 'online' and state = 'held'";
    assert_eq!(kit.count(saved).await, 1);
}

/// Player number `n` asks for four hours that nobody else here wants.
async fn four_hours(kit: &Kit, address: &str, n: usize, who: Value) -> (StatusCode, Value) {
    let first = 7 + n / 5 * 4;
    let hours: Vec<String> = (first..first + 4)
        .map(|hour| format!("2027-03-04 {hour:02}:00"))
        .collect();
    let hours: Vec<&str> = hours.iter().map(String::as_str).collect();
    let form = with(player(kit, n, n as i32 % 5 + 1, &hours), who);
    hold_from(kit, address, &form).await
}

/// The same with a proof, so that they wait for a clerk. The link.
async fn unchecked(kit: &Kit, address: &str, n: usize, who: Value) -> As {
    let (status, answer) = four_hours(kit, address, n, who).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let link = link(&answer);
    let (status, proof) = prove(kit, &link).await;
    assert_eq!(status, StatusCode::OK, "{proof}");
    link
}

async fn set(kit: &Kit, state: &str, name: &str) {
    sqlx::query("update booking set state = $1 where name = $2")
        .bind(state)
        .bind(name)
        .execute(&kit.admin)
        .await
        .expect("state");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_8_eight_open_hours_for_one_person(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = json!({"email": "ana@example.com", "mobile": "0917 123 4567"});
    for n in 0..2 {
        unchecked(&kit, "198.51.100.1", n, ana.clone()).await;
    }
    let one_more = |hour: usize, who: &Value| {
        let form = player(&kit, 9, 5, &[&format!("2027-03-05 {hour}:00")]);
        with(form, who.clone())
    };
    let same_email = json!({"email": "ANA@example.com"});
    let same_mobile = json!({"mobile": "+63 917 123 4567"});
    for same in [&same_email, &same_mobile] {
        let ninth = hold_from(&kit, "198.51.100.2", &one_more(19, same)).await;
        assert_eq!(refusal(&ninth), (409, "open_hours"), "{same}");
        let sentence = "At most 8 of your court hours can wait for payment or for our check at a time. Please wait \
                        until we have checked your payment, or ask at the desk.";
        assert_eq!(ninth.1["message"], sentence);
    }
    assert_eq!(kit.count("select count(*) from booking").await, 2);

    // Whatever the clerk decides makes room, and so does the end of a hold.
    let states = ["confirmed", "rejected", "no_court", "refunded", "ran_out"];
    for (n, state) in states.into_iter().enumerate() {
        set(&kit, state, "Player 0").await;
        let form = one_more(10 + n, &same_email);
        let (status, answer) = hold_from(&kit, "198.51.100.2", &form).await;
        assert_eq!(status, StatusCode::OK, "{state}: {answer}");
        set(&kit, "ran_out", "Player 9").await;
        set(&kit, "to_check", "Player 0").await;
        let ninth = hold_from(&kit, "198.51.100.2", &one_more(19, &same_email)).await;
        assert_eq!(refusal(&ninth), (409, "open_hours"), "{state}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_8_twenty_four_open_hours_for_one_connection(db: PgPool) {
    let kit = Kit::venue(db).await;
    let house = "198.51.100.1";
    for n in 0..5 {
        unchecked(&kit, house, n, json!({})).await;
    }
    // Unpaid and unchecked together.
    let (status, answer) = four_hours(&kit, house, 5, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let more = player(&kit, 9, 5, &["2027-03-05 19:00"]);
    let refused = hold_from(&kit, house, &more).await;
    assert_eq!(refusal(&refused), (429, "open_hours"));
    let sentence = "Too many court hours from this internet connection wait for payment or for our check. Please wait \
                    until we have checked a payment, or ask at the desk.";
    assert_eq!(refused.1["message"], sentence);
    // The load test comes from one connection.
    let kit = kit.with(|app| {
        let mut settings = (*app.settings).clone();
        (settings.test_copy, settings.limit_factor) = (true, 1000);
        app.settings = std::sync::Arc::new(settings);
    });
    let (status, answer) = hold_from(&kit, house, &more).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_8_open_hours_also_hold_at_the_same_moment(db: PgPool) {
    let kit = Kit::venue(db).await;
    let worked = |all: &[(StatusCode, Value)]| all.iter().filter(|(s, _)| *s == 200).count();
    let ana = json!({"email": "ana@example.com", "mobile": "0917 123 4567"});
    unchecked(&kit, "198.51.100.1", 0, ana.clone()).await;
    let tabs = join_all((1..4).map(|n| {
        let (kit, ana) = (&kit, ana.clone());
        async move { four_hours(kit, &format!("198.51.100.{n}"), n, ana).await }
    }));
    assert_eq!(worked(&tabs.await), 1);

    let house = "198.51.100.200";
    for n in 5..10 {
        unchecked(&kit, house, n, json!({})).await;
    }
    let kit = &kit;
    let last = join_all((10..13).map(|n| four_hours(kit, house, n, json!({}))));
    assert_eq!(worked(&last.await), 1);
}

/// A proof after the 15 minutes takes the hours again. The holds themselves do not count any more by then.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_8_late_proofs_are_no_way_around_the_open_hours(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ana = json!({"email": "ana@example.com", "mobile": "0917 123 4567"});
    // The address that `prove` sends from.
    let here = "203.0.113.7";
    let mut late = Vec::new();
    for n in 0..5 {
        let who = if n < 2 { ana.clone() } else { json!({}) };
        let (status, answer) = four_hours(&kit, here, n, who).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        late.push(link(&answer));
    }
    kit.at("2027-03-01 09:15:00");
    for n in 5..7 {
        unchecked(&kit, here, n, ana.clone()).await;
    }
    let taken = "select count(*) from court_hour h join booking b on b.id = h.booking_id where b.state = 'to_check'";
    let to_settle = "select count(*) from to_settle where why = 'slot_gone' and closed_at is null";
    // She has as many hours as one person may have, so these two do not get theirs back. But she may have paid, and
    // somebody else could have used up her hours with her email. So her money comes on the list.
    for link in &late[..2] {
        let (status, booking) = prove(&kit, link).await;
        assert_eq!(
            (status, &booking["state"]),
            (StatusCode::OK, &json!("no_court"))
        );
    }
    assert_eq!(kit.count(to_settle).await, 2);
    assert_eq!(kit.count(taken).await, 8);
    let free = player(&kit, 20, 1, &["2027-03-04 07:00"]);
    assert_eq!(
        hold_from(&kit, "198.51.100.9", &free).await.0,
        StatusCode::OK
    );

    // For this connection they count like those with a court: 16 of its 24 hours.
    for link in &late[2..4] {
        let (status, booking) = prove(&kit, link).await;
        assert_eq!(
            (status, &booking["state"]),
            (StatusCode::OK, &json!("to_check"))
        );
    }
    let refused = four_hours(&kit, here, 12, json!({})).await;
    assert_eq!(refusal(&refused), (429, "open_hours"));
    let refused = prove(&kit, &late[4]).await;
    assert_eq!(refusal(&refused), (429, "open_hours"));
    // Nothing is lost: when a clerk has decided, the same proof is taken.
    let (_, booking) = kit.get("/api/booking", &late[4]).await;
    assert_eq!(booking["takes_proof"], true);
    assert_eq!(kit.count("select count(*) from payment").await, 6);
    set(&kit, "confirmed", "Player 5").await;
    assert_eq!(prove(&kit, &late[4]).await.0, StatusCode::OK);
}

/// Where a booking came from is known as long as something about it waits for a clerk, and no longer. What is written
/// down is no address, and it is there after a restart.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_a_connection_is_known_only_while_something_waits(db: PgPool) {
    let kit = Kit::venue(db).await;
    let here = "203.0.113.7";
    let known = "select count(*) from booking_connection";
    let forget = || crate::public::forget_connections(&kit.app);
    unchecked(&kit, here, 0, json!({})).await;
    let (_, late) = four_hours(&kit, here, 1, json!({})).await;
    four_hours(&kit, here, 2, json!({})).await;
    forget().await.expect("the job");
    assert_eq!(kit.count(known).await, 3);
    let signs: Vec<Vec<u8>> =
        sqlx::query_scalar("select distinct connection from booking_connection")
            .fetch_all(&kit.admin)
            .await
            .expect("signs");
    assert_eq!(signs.len(), 1, "one connection");
    let address: std::net::IpAddr = here.parse().expect("an address");
    let what = format!("connection {:?}", Some(address));
    assert_eq!(signs[0], crate::auth::sign_of(&kit.app, &what));
    let mut other = kit.app.clone();
    let mut settings = (*other.settings).clone();
    settings.secret_key = "B".repeat(43) + "=";
    other.settings = std::sync::Arc::new(settings);
    assert_ne!(signs[0], crate::auth::sign_of(&other, &what));

    // Player 1 is late, and somebody else has the court by now.
    kit.at("2027-03-01 09:15:00");
    let quick = player(&kit, 30, 2, &["2027-03-04 07:00"]);
    assert_eq!(
        hold_from(&kit, "198.51.100.9", &quick).await.0,
        StatusCode::OK
    );
    let (_, booking) = prove(&kit, &link(&late)).await;
    assert_eq!(booking["state"], "no_court");
    crate::bookings::sweep(&kit.app).await.expect("sweep");
    forget().await.expect("the job");
    assert_eq!(
        kit.count(known).await,
        3,
        "0 to check, 1 to settle, 30 held"
    );

    set(&kit, "confirmed", "Player 0").await;
    let settled = "update to_settle set closed_at = now(), closed_how = 'refund'";
    sqlx::query(settled)
        .execute(&kit.admin)
        .await
        .expect("settled");
    forget().await.expect("the job");
    assert_eq!(kit.count(known).await, 1);

    // The hold of player 30 runs out, and a late proof arrives in the same moment as the job.
    kit.at("2027-03-01 09:31:00");
    crate::bookings::sweep(&kit.app).await.expect("sweep");
    let mut proof = kit.admin.begin().await.expect("begin");
    for step in [
        "update booking set state = 'to_check' where state = 'ran_out' and name = 'Player 30'",
        "update booking_connection set connection = connection",
    ] {
        sqlx::query(step).execute(&mut *proof).await.expect(step);
    }
    let waits = "select count(*) from pg_stat_activity
                 where datname = current_database() and wait_event_type = 'Lock'";
    let arrives = async {
        while kit.count(waits).await == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        proof.commit().await.expect("proof");
    };
    let (job, ()) = tokio::join!(forget(), arrives);
    assert!(job.is_err(), "it comes again in a minute");
    forget().await.expect("the job");
    assert_eq!(kit.count(known).await, 1);
}

/// Everybody together leaves a quarter of each day to those who come later. 5 courts for 17 hours are 85 court hours, so
/// 63 of them may wait for money or for a clerk.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_many_connections_do_not_take_a_whole_day(db: PgPool) {
    let kit = Kit::venue(db).await;
    let from = |n: usize| format!("198.51.100.{n}");
    let (status, late) = four_hours(&kit, &from(99), 19, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{late}");
    kit.at("2027-03-01 09:15:00");
    for n in 0..15 {
        let (status, answer) = four_hours(&kit, &from(n), n, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    // 3 are left. Three players want them at the same moment.
    let evening = ["2027-03-04 19:00", "2027-03-04 20:00", "2027-03-04 21:00"];
    let last = join_all((1..4).map(|court| {
        let form = player(&kit, 20 + court, court as i32, &evening);
        let (kit, address) = (&kit, from(20 + court));
        async move { hold_from(kit, &address, &form).await }
    }));
    let last = last.await;
    let (worked, refused): (Vec<_>, Vec<_>) = last.iter().partition(|(status, _)| *status == 200);
    assert_eq!((worked.len(), refused.len()), (1, 2), "{last:?}");
    for answer in refused {
        assert_eq!(refusal(answer), (409, "open_hours"));
        let sentence = "Too many court hours of this day wait for payment or for our check right now. Please choose \
                        another day, try again later, or ask at the desk.";
        assert_eq!(answer.1["message"], sentence);
    }
    // Who paid too late for a full day gets the money back or another time. The next day is not touched.
    let (status, booking) = prove(&kit, &link(&late)).await;
    assert_eq!(
        (status, &booking["state"]),
        (StatusCode::OK, &json!("no_court"))
    );
    let tomorrow = player(&kit, 40, 5, &["2027-03-05 19:00"]);
    assert_eq!(
        hold_from(&kit, &from(40), &tomorrow).await.0,
        StatusCode::OK
    );
}

/// Audit: one internet connection, the real limits, one hold a minute, and an invented proof for each of them.
#[sqlx::test(migrations = "../../migrations")]
async fn audit_invented_proofs_do_not_take_a_whole_day(db: PgPool) {
    let kit = Kit::venue(db).await.with(|app| {
        let limits = crate::people::access::Limits::new(&app.clock, 1);
        app.limits = std::sync::Arc::new(limits);
    });
    let mut taken = 0;
    for n in 0..20_usize {
        kit.at(&format!("2027-03-01 09:{n:02}:00"));
        let (court, first) = (n as i32 % 5 + 1, 7 + n / 5 * 4);
        let hours: Vec<String> = (first..first + 4)
            .map(|hour| format!("2027-03-02 {hour:02}:00"))
            .collect();
        let hours: Vec<&str> = hours.iter().map(String::as_str).collect();
        let form = player(&kit, n, court, &hours);
        // The same address as in `prove`.
        let (status, answer) = hold_from(&kit, "203.0.113.7", &form).await;
        if status != StatusCode::OK || prove(&kit, &link(&answer)).await.0 != StatusCode::OK {
            break;
        }
        taken += hours.len();
    }
    // Six holds of four hours are what the limits table lets one connection keep without money.
    assert!(
        taken <= 24,
        "{taken} of the 85 court hours of tomorrow are gone after 20 minutes"
    );
}
