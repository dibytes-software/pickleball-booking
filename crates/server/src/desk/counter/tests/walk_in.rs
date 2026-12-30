//! Walk-ins, and sales that were written on paper.

use axum::http::Method;
use futures_util::FutureExt;

use super::*;

/// One hour in cash, nothing else.
fn cash(court: i32, hour: &str, name: &str) -> Value {
    json!({
        "court_id": court, "hours": [manila(hour)], "name": name, "email": null, "mobile": null, "method": "cash",
        "reference_number": null, "discount": null, "company": null, "paper": null,
    })
}

async fn enter(kit: &Kit, who: &As, form: &Value) -> (StatusCode, Value) {
    kit.post("/api/staff/walk-ins", who, form.clone()).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_18_at_the_counter_the_running_hour_is_for_sale(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:59:59");
    let ben = kit.sign_in("Ben").await;
    let wish = |paper: bool| {
        let hours = [manila("2027-03-03 19:00")];
        json!({"hours": hours, "discount": null, "paper": paper})
    };
    let (status, quote) = kit.post("/api/staff/quote", &ben, wish(false)).await;
    assert_eq!(status, StatusCode::OK, "{quote}");
    assert_eq!(quote["amounts"]["total"], "400.00");
    assert_eq!(quote["lines"][0]["price"], "400.00");
    let form = cash(1, "2027-03-03 19:00", "Leo");
    let (status, answer) = enter(&kit, &ben, &form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["amounts"]["total"], "400.00");
    assert_eq!(answer["booking"]["booking"]["state"], "confirmed");

    kit.at("2027-03-03 20:00:00");
    let form = cash(2, "2027-03-03 19:00", "Leo");
    for refused in [
        enter(&kit, &ben, &form).await,
        kit.post("/api/staff/quote", &ben, wish(false)).await,
    ] {
        assert_eq!(refused.0, StatusCode::BAD_REQUEST);
        assert_eq!(refused.1["message"], "This hour has already ended");
    }
    // Written on paper while it ran.
    let (status, _) = kit.post("/api/staff/quote", &ben, wish(true)).await;
    assert_eq!(status, StatusCode::OK);
}

/// The same request came in twice. The first one fails after 8 PM, and the second one is not earlier than that.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_18_a_walk_in_reads_the_clock_when_its_turn_comes(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 19:59:59");
    let ben = kit.sign_in("Ben").await;
    let first = "insert into request (key, what, created_at)
        values ('018f0000-0000-7000-8000-000000000001', 'x', '2027-03-03')";
    let key: Uuid = "018f0000-0000-7000-8000-000000000001".parse().expect("key");
    let form = cash(1, "2027-03-03 19:00", "Leo");
    let request = kit.send(Method::POST, "/api/staff/walk-ins", &ben, key, form);
    let until = "2027-03-03 20:00:00";
    let answers = kit
        .behind_a_lock(first, until, vec![request.boxed_local()])
        .await;
    assert_eq!(answers[0].0, StatusCode::BAD_REQUEST, "{}", answers[0].1);
    assert_eq!(answers[0].1["message"], "This hour has already ended");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_27_walk_in_against_online(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 14:00:00");
    let three = "2027-03-03 15:00";
    booked(&kit, "held", "Ana", 1, &[three], None).await;
    let ben = kit.sign_in("Ben").await;
    let (status, answer) = enter(&kit, &ben, &cash(1, three, "Leo")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("taken"))
    );
    assert_eq!(
        answer["message"],
        "This time is taken. Free then: Court 2, Court 3, Court 4, Court 5."
    );
    let hour = &answer["data"]["taken"][0];
    assert_eq!(
        (&hour["court_id"], &hour["what"]),
        (&json!(1), &json!("held"))
    );
    assert_eq!(hour["hold_ends_at"], "2027-03-03T06:15:00Z");
    // Nothing of the refused sale is left.
    assert_eq!(kit.count("select count(*) from booking").await, 1);
    assert_eq!(kit.count("select count(*) from payment").await, 0);

    // The other way round.
    let (status, _) = enter(&kit, &ben, &cash(2, three, "Leo")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!hold(&kit, 2, three).await, "Ana is refused");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_23_paid_and_confirmed_on_the_spot(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let mut form = cash(3, "2027-03-03 19:00", " Ramon ");
    form["method"] = json!("gcash");
    form["discount"] = json!({"kind": "senior", "id_number": "SC-12345"});
    let (status, answer) = enter(&kit, &ben, &form).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = answer["fields"].as_object().expect("fields");
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["reference_number"]);

    form["reference_number"] = json!("9012 345 678901");
    let (status, answer) = enter(&kit, &ben, &form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let r = &answer["booking"];
    let code = r["booking"]["code"].as_str().expect("code");
    let link = answer["link"].as_str().expect("link");
    let opens = format!("https://courts.example/booking#{code}.");
    assert!(link.starts_with(&opens), "{link}");
    assert_eq!(
        (&r["channel"], &r["made_by"]),
        (&json!("counter"), &json!("Ben"))
    );
    assert_eq!(r["booking"]["name"], "Ramon");
    assert_eq!(r["amounts"]["total"], "285.71");
    assert_eq!(r["payments"][0]["amount_arrived"], "285.71");
    assert_eq!(r["payments"][0]["decision"]["what"], "approved");
    assert_eq!(r["documents"][0]["number"], 42);
    assert_eq!(r["emails"], json!([]));
    let said = r["history"][0]["sentence"].as_str().expect("sentence");
    assert!(said.starts_with("Walk-in entered: "), "{said}");
    // The card was seen at the counter, so the door does not ask for it.
    let scan = json!({"code": code});
    let (_, door) = kit.post("/api/staff/check-in", &ben, scan).await;
    assert_eq!(door["answer"], "in");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_walk_in_with_an_email_gets_the_usual_email(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let mut form = cash(3, "2027-03-03 19:00", "Leo");
    form["email"] = json!("leo@example.com");
    form["company"] = json!({"name": "Leo Trading", "address": "", "tin": "12"});
    form["mobile"] = json!("12");
    let (status, answer) = enter(&kit, &ben, &form).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = answer["fields"].as_object().expect("fields");
    let wrong: Vec<_> = fields.keys().collect();
    assert_eq!(wrong, ["company.address", "company.tin", "mobile"]);
    form["company"] = Value::Null;
    form["mobile"] = json!("");
    let (status, answer) = enter(&kit, &ben, &form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let email = &answer["booking"]["emails"][0];
    assert_eq!(
        (&email["kind"], &email["to"]),
        (&json!("yours"), &json!("leo@example.com"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_39_a_sale_from_the_outage_is_typed_in_later(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    kit.at("2027-03-04 08:00:00");
    let ben = kit.sign_in("Ben").await;
    let on_paper = |court: i32, number: &str, date: &str| {
        let mut form = cash(court, "2027-03-03 19:00", "Leo");
        form["paper"] = json!({"number": number, "date": date});
        form
    };
    let (status, answer) = enter(&kit, &ben, &on_paper(2, "000124", "2027-03-03")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("taken"))
    );

    let (status, answer) = enter(&kit, &ben, &on_paper(1, "000124", "2027-03-03")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let r = &answer["booking"];
    assert_eq!(r["channel"], "paper");
    assert_eq!(
        (&r["paper_number"], &r["paper_date"]),
        (&json!("000124"), &json!("2027-03-03"))
    );
    assert_eq!(r["documents"][0]["number"], 43);
    let cited =
        "select count(*) from sales_document d join payment p on p.booking_id = d.booking_id
        where d.number = 43 and d.issued_on = '2027-03-04' and d.paper_number = '000124'
          and d.paper_date = '2027-03-03' and p.arrived_on = '2027-03-03'";
    assert_eq!(kit.count(cited).await, 1);

    let (status, answer) = enter(&kit, &ben, &on_paper(3, "000124", "2027-03-03")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("number_used"))
    );
    let (status, answer) = enter(&kit, &ben, &on_paper(3, "", "2027-03-05")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let fields = answer["fields"].as_object().expect("fields");
    assert_eq!(
        fields.keys().collect::<Vec<_>>(),
        ["paper.date", "paper.number"]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_idempotent_retry_of_a_walk_in(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let ben = kit.sign_in("Ben").await;
    let form = cash(1, "2027-03-03 19:00", "Leo");
    let key = Uuid::now_v7();
    let post = axum::http::Method::POST;
    let send = || kit.send(post.clone(), "/api/staff/walk-ins", &ben, key, form.clone());
    let answers = futures_util::future::join_all((0..8).map(|_| send())).await;
    assert_eq!(answers[0].0, StatusCode::OK, "{}", answers[0].1);
    assert!(answers.iter().all(|answer| *answer == answers[0]));
    assert_eq!(kit.count("select count(*) from booking").await, 1);
    assert_eq!(kit.count("select count(*) from payment").await, 1);
    assert_eq!(kit.count("select count(*) from activity_log").await, 1);
}

/// Audit: the same transfer is shown at the counter twice. FR-17 warns about it, but only for proof sent online.
#[sqlx::test(migrations = "../../migrations")]
async fn audit_a_used_number_is_noticed_at_the_counter(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let gcash = |court: i32, name: &str| {
        let mut form = cash(court, "2027-03-01 10:00", name);
        form["method"] = json!("gcash");
        form["reference_number"] = json!("1234 567 890123");
        form
    };
    let (status, first) = enter(&kit, &ben, &gcash(1, "Leo")).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let code = first["booking"]["booking"]["code"].as_str().expect("code");
    let (status, second) = enter(&kit, &ben, &gcash(2, "Ramon")).await;
    let told = second.to_string().contains(code);
    assert!(
        status != StatusCode::OK || told,
        "sold for a number that already paid for {code}"
    );
}
