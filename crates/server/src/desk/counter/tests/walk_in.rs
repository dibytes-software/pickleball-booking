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

/// Ben forgot the discount. The owner reverses, Ben rejects and enters the same paper again (FR-39).
#[sqlx::test(migrations = "../../migrations")]
async fn gv_38_a_rejected_sale_gives_its_paper_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:00:00");
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let mut sale = cash(1, "2027-03-03 19:00", "Ramon");
    sale["paper"] = json!({"number": "000124", "date": "2027-03-03"});
    let (status, first) = enter(&kit, &ben, &sale).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let text = |value: &Value| value.as_str().expect("text").to_owned();
    let code = text(&first["booking"]["booking"]["code"]);
    let payment = text(&first["booking"]["payments"][0]["id"]);
    let step = |what: &str, body: Value| {
        let path = format!("/api/staff/payments/{payment}/{what}");
        let (kit, ben) = (&kit, &ben);
        async move {
            let (status, answer) = kit.post(&path, ben, body).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
        }
    };
    let no_money = json!({"reason": "no_money", "amount_arrived": "0.00"});
    let why = json!({"reason": "The discount was forgotten"});
    let (status, r) = act(&kit, &carla, &code, "reverse", why.clone()).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    step("reject", no_money.clone()).await;

    // Taken back while nobody else has used the paper: the next invoice cites it again.
    step("take-back", Value::Null).await;
    step("approve", json!({"amount_arrived": "400.00"})).await;
    let cites =
        "select count(*) from sales_document where kind = 'invoice' and paper_number = '000124'";
    assert_eq!(kit.count(cites).await, 2);
    let (status, r) = act(&kit, &carla, &code, "reverse", why).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    step("reject", no_money).await;

    sale["discount"] = json!({"kind": "senior", "id_number": "SC-0001"});
    let (status, second) = enter(&kit, &ben, &sale).await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["booking"]["paper_number"], "000124");
    assert_eq!(second["booking"]["amounts"]["total"], "285.71");
    assert_eq!(kit.count(cites).await, 3);

    // Now the paper belongs to the second sale, also when the first rejection is taken back.
    step("take-back", Value::Null).await;
    let r = look(&kit, &ben, &code).await;
    assert_eq!(
        (
            &r["booking"]["state"],
            &r["paper_number"],
            &r["paper_needed"]
        ),
        (&json!("no_court"), &Value::Null, &json!(false))
    );
    let entry = &r["history"][0];
    assert_eq!(entry["old_value"]["paper_number"], "000124");
    assert_eq!(entry["new_value"]["paper_number"], Value::Null);
}

/// Nobody could email the invoice of a walk-in. The address comes later, and the second one also gets a new court.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_34_an_invoice_that_never_went_out(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    let ben = kit.sign_in("Ben").await;
    let hour = "2027-03-03 19:00";
    for (court, moved) in [(1, false), (2, true)] {
        let (status, answer) = enter(&kit, &ben, &cash(court, hour, "Leo")).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let code = answer["booking"]["booking"]["code"].as_str().expect("code");
        let address = json!({"name": "Leo", "email": "leo@courts.example", "mobile": null});
        let (status, r) = act(&kit, &ben, code, "contact", address).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        let may = r["may"].as_array().expect("may");
        assert!(may.contains(&json!("send_again")), "{may:?}");
        if moved {
            let place = json!({"court_id": 3, "hours": [manila(hour)]});
            let (status, r) = act(&kit, &ben, code, "move", place).await;
            assert_eq!(status, StatusCode::OK, "{r}");
        }
        let (status, r) = act(&kit, &ben, code, "send-again", Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{r}");
    }
    let first_copies = "select count(*) from email e join sales_document d on d.id = e.document_id
        where e.kind = 'yours' and d.number in (42, 43) and e.data->'reprint' is null";
    assert_eq!(kit.count(first_copies).await, 2);
}

/// The same transfer is shown for a second walk-in. The words and the field are those of the desk (GV-34).
#[sqlx::test(migrations = "../../migrations")]
async fn fr_17_a_used_number_at_the_counter_needs_a_reason(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:00:00");
    let ben = kit.sign_in("Ben").await;
    let gcash = |court: i32, number: &str, why: Value| {
        let mut form = cash(court, "2027-03-03 19:00", "Leo");
        form["method"] = json!("gcash");
        form["reference_number"] = json!(number);
        form["reuse_reason"] = why;
        form
    };
    // A reason that nobody asked for is not kept.
    let (status, first) = enter(&kit, &ben, &gcash(1, "1234 567 890123", json!("Not asked"))).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let used = json!([{
        "what": "number", "code": first["booking"]["booking"]["code"], "day": "2027-03-03",
    }]);

    let (status, answer) = enter(&kit, &ben, &gcash(2, "1234567890123", Value::Null)).await;
    assert_eq!(
        (status, &answer["code"], &answer["data"]),
        (StatusCode::BAD_REQUEST, &json!("reason_needed"), &used)
    );
    assert_eq!(
        answer["message"],
        "This proof was used before. Write why you approve it"
    );
    let (status, answer) = enter(&kit, &ben, &gcash(2, "1234567890123", json!("ok"))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(answer["fields"]["reuse_reason"].is_string(), "{answer}");
    assert_eq!(kit.count("select count(*) from booking").await, 1);
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);

    let why = json!("One transfer for both courts, checked in GCash");
    let (status, answer) = enter(&kit, &ben, &gcash(2, "1234567890123", why)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for kept in [
        "select count(*) from payment where reuse_reason is not null",
        "select count(*) from payment where reuse_reason = 'One transfer for both courts, checked in GCash'",
        "select count(*) from activity_log where action = 'walk_in.entered'
           and reason = 'One transfer for both courts, checked in GCash'",
    ] {
        assert_eq!(kit.count(kept).await, 1, "{kept}");
    }
}

/// Two clerks are shown the same transfer in the same moment.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_17_one_number_at_two_counters_at_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:00:00");
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    let gcash = |court: i32| {
        let mut form = cash(court, "2027-03-03 19:00", "Leo");
        form["method"] = json!("gcash");
        form["reference_number"] = json!("1234 567 890123");
        form
    };
    let (one, two) = (gcash(1), gcash(2));
    let (one, two) = tokio::join!(enter(&kit, &ben, &one), enter(&kit, &mia, &two));
    let mut answers = [one.0, two.0];
    answers.sort_unstable();
    assert_eq!(answers, [StatusCode::OK, StatusCode::BAD_REQUEST]);
}
