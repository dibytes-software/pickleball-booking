//! At the door: scans, typed codes, and a legal discount without its card.

use super::*;

const SEVEN: &[&str] = &["2027-03-03 19:00"];

async fn scan(kit: &Kit, who: &As, code: &str) -> Value {
    let (status, answer) = kit
        .post("/api/staff/check-in", who, json!({"code": code}))
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

async fn sentence(kit: &Kit, who: &As, code: &str) -> String {
    let answer = scan(kit, who, code).await;
    answer["sentence"].as_str().expect("sentence").to_owned()
}

/// What the player's QR code says.
async fn qr(kit: &Kit, code: &str) -> String {
    sqlx::query_scalar(
        "select d.token from door_code d join booking b on b.id = d.booking_id
         where b.code = $1 and d.replaced_at is null",
    )
    .bind(code)
    .fetch_one(&kit.admin)
    .await
    .expect("door code")
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_46_counts_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let ana = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let leo = booked(&kit, "confirmed", "Leo", 3, SEVEN, None).await;
    let mia = booked(&kit, "confirmed", "Mia", 4, SEVEN, None).await;
    let token = qr(&kit, &ana).await;

    kit.at("2027-03-03 18:52:00");
    let ben = kit.sign_in("Ben").await;
    let first = scan(&kit, &ben, &token).await;
    assert_eq!(first["answer"], "in");
    assert_eq!(first["sentence"], "Court 2, 7 to 8 PM, Ana, paid");
    assert_eq!(first["booking"]["checked_in_at"], "2027-03-03T10:52:00Z");
    kit.at("2027-03-03 18:55:00");
    let again = scan(&kit, &ben, &token).await;
    assert_eq!(again["answer"], "already_in");
    assert_eq!(again["sentence"], "Already checked in at 6:52 PM by Ben");
    let (status, r) = act(&kit, &ben, &ana, "undo-check-in", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["booking"]["checked_in_at"], Value::Null);
    assert_eq!(scan(&kit, &ben, &token).await["answer"], "in");

    kit.at("2027-03-03 19:59:59");
    let ben = kit.sign_in("Ben").await;
    assert_eq!(scan(&kit, &ben, &leo).await["answer"], "in");
    kit.at("2027-03-03 20:00:00");
    let ended = "This booking ended at 8 PM";
    assert_eq!(sentence(&kit, &ben, &mia).await, ended);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_47_not_valid(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:12:00");
    let ana = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let leo = booked(&kit, "to_check", "Leo", 3, SEVEN, None).await;
    let ben = kit.sign_in("Ben").await;
    let old = qr(&kit, &ana).await;
    let wrong_day = "This is for Wed 3 Mar, 7 PM";
    assert_eq!(sentence(&kit, &ben, &old).await, wrong_day);

    // A move, or an approval after a reversal, gives a new code.
    let now = kit.app.clock.now();
    let id = sqlx::query_scalar("select id from booking where code = $1").bind(&ana);
    let id: Uuid = id.fetch_one(&kit.admin).await.expect("booking");
    let mut tx = kit.app.db.begin().await.expect("begin");
    let new = bookings::new_door_code(&mut tx, now, id).await;
    new.expect("a new code");
    tx.commit().await.expect("commit");

    kit.at("2027-03-03 18:52:00");
    let ben = kit.sign_in("Ben").await;
    let replaced = "This code was replaced";
    assert_eq!(sentence(&kit, &ben, &old).await, replaced);
    assert_eq!(sentence(&kit, &ben, &leo).await, "Not approved");
    for unknown in ["KT7-42Q", "not a code", ""] {
        let answer = scan(&kit, &ben, unknown).await;
        let nothing_else =
            json!({"answer": "not_found", "sentence": "Not found", "booking": null, "card": null});
        assert_eq!(answer, nothing_else);
    }
    let checked_in = "select count(*) from booking where checked_in_at is not null";
    assert_eq!(kit.count(checked_in).await, 0);
    assert_eq!(
        scan(&kit, &ben, &qr(&kit, &ana).await).await["answer"],
        "in"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_25_a_typed_code_and_a_player_who_came_late(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    kit.at("2027-03-03 19:20:00");
    let ben = kit.sign_in("Ben").await;
    let (status, _) = act(&kit, &ben, &code, "missed", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let typed = code.to_lowercase().replace('-', " ");
    let answer = scan(&kit, &ben, &typed).await;
    assert_eq!(answer["answer"], "in");
    assert_eq!(answer["booking"]["missed_at"], Value::Null);

    let r = look(&kit, &ben, &code).await;
    assert_eq!(r["booking"]["missed_at"], Value::Null);
    let said = &r["history"][0]["sentence"];
    assert_eq!(said, "Checked in: did not come from yes to no");
    let (status, _) = act(&kit, &ben, &code, "missed", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "checked in and missed");
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_no_lost_update_two_scans_at_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    for _ in 0..10 {
        let scans = (0..8).map(|n| scan(&kit, if n % 2 == 0 { &ben } else { &mia }, &code));
        let answers = futures_util::future::join_all(scans).await;
        let counted = answers.iter().filter(|a| a["answer"] == "in").count();
        let refused = answers.iter().filter(|a| a["answer"] == "already_in");
        assert_eq!((counted, refused.count()), (1, 7));
        let (status, _) = act(&kit, &ben, &code, "undo-check-in", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
    }
    let entries = "select count(*) from activity_log where action = 'check_in.done'";
    assert_eq!(kit.count(entries).await, 10);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_11_no_card_at_the_door(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    let senior = Some(DiscountKind::Senior);
    let senior = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let athlete = Some(DiscountKind::Athlete);
    let athlete = booked(&kit, "confirmed", "Mia", 4, SEVEN, athlete).await;
    kit.at("2027-03-03 18:52:00");
    let ben = kit.sign_in("Ben").await;

    for (code, paid, more, invoice, memo) in [
        (&senior, "285.71", "114.29", 44, 1),
        (&athlete, "320.00", "80.00", 45, 2),
    ] {
        let answer = scan(&kit, &ben, code).await;
        assert_eq!(answer["answer"], "card");
        assert_eq!(answer["card"]["to_pay_without"], more);
        assert_eq!(answer["card"]["id_number"], "SC-12345");
        assert_eq!(answer["booking"]["checked_in_at"], Value::Null);

        let cash = json!({"method": "cash", "reference_number": null});
        let (status, r) = act(&kit, &ben, code, "no-card", cash).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        let difference = &r["payments"][1];
        assert_eq!(difference["purpose"], "difference");
        assert_eq!(difference["amount_arrived"], more);
        assert_eq!(difference["decision"]["by"], "Ben");
        let papers = r["documents"].as_array().expect("documents");
        let papers: Vec<_> = papers
            .iter()
            .map(|d| {
                (
                    d["kind"].as_str(),
                    d["number"].as_i64(),
                    d["total"].as_str(),
                )
            })
            .collect();
        assert_eq!(papers[1], (Some("credit_memo"), Some(memo), Some(paid)));
        assert_eq!(papers[2], (Some("invoice"), Some(invoice), Some("400.00")));
        assert_eq!(r["amounts"]["before_vat"], "357.14");
        assert_eq!(r["amounts"]["vat"], "42.86");
        assert_eq!(r["amounts"]["total"], "400.00");
        assert_eq!(r["discount"], Value::Null);
        assert_eq!(r["booking"]["checked_in_at"], "2027-03-03T10:52:00Z");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_26_the_card_is_seen_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let code = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let ben = kit.sign_in("Ben").await;
    assert_eq!(
        sentence(&kit, &ben, &code).await,
        "Look at the card first: Senior citizen"
    );
    let seen = json!({"code": code, "card_seen": true});
    let (_, answer) = kit.post("/api/staff/check-in", &ben, seen).await;
    assert_eq!(answer["answer"], "in");
    // After an undo nobody has to look again, and there is no difference to pay any more.
    act(&kit, &ben, &code, "undo-check-in", Value::Null).await;
    let cash = json!({"method": "cash"});
    let (status, _) = act(&kit, &ben, &code, "no-card", cash).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(scan(&kit, &ben, &code).await["answer"], "in");
}

/// Before the permit the paper invoice over the discounted price does not count any more.
#[sqlx::test(migrations = "../../migrations")]
async fn without_a_permit_the_booking_waits_for_a_new_paper_number(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let code = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    sqlx::query("update booking set paper_number = '000124', paper_date = '2027-03-03'")
        .execute(&kit.admin)
        .await
        .expect("paper");
    let ben = kit.sign_in("Ben").await;
    let wallet = json!({"method": "gcash", "reference_number": ""});
    let (status, answer) = act(&kit, &ben, &code, "no-card", wallet).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(answer["fields"]["reference_number"].is_string());
    let wallet = json!({
        "method": "gcash", "reference_number": "9012 345 678901", "paper_number": "000124",
    });
    let (status, r) = act(&kit, &ben, &code, "no-card", wallet).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(
        (&r["paper_needed"], &r["paper_number"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(r["payments"][1]["reference_number"], "9012 345 678901");
}

/// The sales list and the discount list add up these documents. Their pages have tests of their own.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_56_ramon_without_his_card(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let senior = Some(DiscountKind::Senior);
    let code = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    kit.at("2027-03-03 18:55:00");
    let ben = kit.sign_in("Ben").await;
    let first = look(&kit, &ben, &code).await;
    assert_eq!(first["documents"][0]["number"], 43);
    assert_eq!(first["amounts"]["discount"], "71.43");
    assert_eq!(first["amounts"]["vatable_sales"], "0.00");
    let cash = json!({"method": "cash", "reference_number": null});
    let (status, r) = act(&kit, &ben, &code, "no-card", cash).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let papers = &r["documents"];
    assert_eq!(
        (&papers[1]["number"], &papers[1]["corrects"]),
        (&json!(1), &json!(43))
    );
    assert_eq!(
        (&papers[2]["number"], &papers[2]["total"]),
        (&json!(44), &json!("400.00"))
    );
    let (total, discount): (rules::Money, rules::Money) = sqlx::query_as(
        "select sum(case when kind = 'invoice' then d.total else -d.total end),
           sum(case when kind = 'invoice' then d.discount else -d.discount end)
         from sales_document d join booking b on b.id = d.booking_id where b.name = 'Ramon'",
    )
    .fetch_one(&kit.admin)
    .await
    .expect("sums");
    assert_eq!((total, discount), (400.into(), 0.into()));

    let invoice_44 = "select count(*) from email e join sales_document d on d.id = e.document_id
        where e.kind = 'yours' and d.kind = 'invoice' and d.number = 44 and e.data->'reprint' is null";
    assert_eq!(kit.count(invoice_44).await, 1, "the new invoice leaves");
    let (status, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let again = "select count(*) from email e join sales_document d on d.id = e.document_id
        where e.kind = 'yours' and d.kind = 'invoice' and d.number = 44 and e.data->'reprint' = 'true'";
    assert_eq!(kit.count(again).await, 1);
}

/// Nobody could email the new invoice when it was made. The address comes later.
#[sqlx::test(migrations = "../../migrations")]
async fn send_again_takes_the_invoice_that_counts_now(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:55:00");
    let senior = Some(DiscountKind::Senior);
    let code = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let ben = kit.sign_in("Ben").await;
    let contact = |email: Option<&str>| json!({"name": "Ramon", "email": email, "mobile": null});
    act(&kit, &ben, &code, "contact", contact(None)).await;
    let (status, r) = act(&kit, &ben, &code, "no-card", json!({"method": "cash"})).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let right = contact(Some("ramon@courts.example"));
    act(&kit, &ben, &code, "contact", right).await;
    let (status, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let sent = "select d.number::bigint from email e join sales_document d on d.id = e.document_id
        where e.to_address = 'ramon@courts.example'";
    assert_eq!(kit.count(sent).await, 43);
}

/// What the player has to pay now is for the owner to say, so nothing happens yet.
#[sqlx::test(migrations = "../../migrations")]
async fn no_card_waits_for_the_owner_when_money_went_back(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let on_paper = booked(&kit, "confirmed", "Mia", 4, SEVEN, senior).await;
    kit.permit(41).await;
    let invoiced = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let ben = kit.sign_in("Ben").await;
    for code in [&on_paper, &invoiced] {
        let back = json!({
            "to_settle_id": null, "amount": "50.00", "method": "cash", "reference_number": null,
            "refunded_on": "2027-03-03", "reason": "The lights were off for a while",
        });
        let (status, r) = act(&kit, &ben, code, "refund", back).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        let everything = "select (select count(*) from sales_document) + (select sum(last_number) from number_series)::bigint
            + (select count(*) from payment) + (select count(*) from email) + (select count(*) from activity_log)";
        let before = (look(&kit, &ben, code).await, kit.count(everything).await);
        let (status, answer) = act(&kit, &ben, code, "no-card", json!({"method": "cash"})).await;
        assert_eq!(
            (status, &answer["code"]),
            (StatusCode::CONFLICT, &json!("not_possible"))
        );
        assert_eq!(
            answer["message"],
            "Part of this payment was sent back already. Ask the owner what the player has to pay now."
        );
        let after = (look(&kit, &ben, code).await, kit.count(everything).await);
        assert_eq!(before, after, "no memo, no number, no payment, no check-in");
    }
}

/// A number on paper is used once, also after its invoice was cancelled. One that was only mistyped stays free.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_41_a_cancelled_paper_number_stays_used(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let ramon = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let leo = booked(&kit, "confirmed", "Leo", 4, SEVEN, None).await;
    let mia = booked(&kit, "to_check", "Mia", 5, SEVEN, None).await;
    let ben = kit.sign_in("Ben").await;
    let paper = |code: &str, number: &str| {
        let (kit, ben, code) = (&kit, &ben, code.to_owned());
        let body = json!({"number": number, "date": "2027-03-03"});
        async move { act(kit, ben, &code, "paper-number", body).await }
    };
    assert_eq!(paper(&ramon, "000123").await.0, StatusCode::OK);
    let cash = json!({"method": "cash", "paper_number": "000123"});
    let (status, r) = act(&kit, &ben, &ramon, "no-card", cash).await;
    assert_eq!((status, &r["paper_number"]), (StatusCode::OK, &Value::Null));

    let used = |(status, answer): (StatusCode, Value)| {
        assert_eq!(
            (status, &answer["code"]),
            (StatusCode::CONFLICT, &json!("number_used"))
        );
    };
    used(paper(&leo, "000123").await);
    used(paper(&ramon, "000123").await);
    let walk_in = json!({
        "court_id": 1, "hours": [manila(SEVEN[0])], "name": "Ana", "method": "cash",
        "paper": {"number": "000123", "date": "2027-03-03"},
    });
    used(kit.post("/api/staff/walk-ins", &ben, walk_in).await);
    let payment: Uuid = sqlx::query_scalar(
        "select p.id from payment p join booking b on b.id = p.booking_id where b.code = $1",
    )
    .bind(&mia)
    .fetch_one(&kit.admin)
    .await
    .expect("payment");
    let approval = json!({
        "amount_arrived": "400.00", "reuse_reason": null, "paper_number": "000123",
    });
    let path = format!("/api/staff/payments/{payment}/approve");
    used(kit.post(&path, &ben, approval).await);

    assert_eq!(paper(&ramon, "000124").await.0, StatusCode::OK);
    assert_eq!(paper(&leo, "000125").await.0, StatusCode::OK);
    assert_eq!(
        paper(&leo, "000126").await.0,
        StatusCode::OK,
        "it was mistyped"
    );
    assert_eq!(
        paper(&ramon, "000125").await.0,
        StatusCode::OK,
        "so it is free"
    );
}

/// 000132 was typed for paper 000123. The person at the door reads the paper, and only that number is cancelled.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_40_the_door_cancels_the_number_on_the_paper(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let ramon = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let leo = booked(&kit, "confirmed", "Leo", 4, SEVEN, None).await;
    let ben = kit.sign_in("Ben").await;
    let paper = |code: &str, number: &str| {
        let (kit, ben, code) = (&kit, &ben, code.to_owned());
        let body = json!({"number": number, "date": "2027-03-03"});
        async move { act(kit, ben, &code, "paper-number", body).await.0 }
    };
    assert_eq!(paper(&ramon, "000132").await, StatusCode::OK);
    assert_eq!(paper(&leo, "000150").await, StatusCode::OK);
    let card = scan(&kit, &ben, &ramon).await["card"].clone();
    assert_eq!(card["paper_number"], "000132");

    let before = look(&kit, &ben, &ramon).await;
    let cash = json!({"method": "cash"});
    let (status, answer) = act(&kit, &ben, &ramon, "no-card", cash).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert_eq!(
        answer["fields"]["paper_number"],
        "Type the number that stands on the paper invoice. 000132 was noted"
    );
    let of_leo = json!({"method": "cash", "paper_number": "000150"});
    let (status, answer) = act(&kit, &ben, &ramon, "no-card", of_leo).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::CONFLICT, &json!("number_used"))
    );
    assert_eq!(look(&kit, &ben, &ramon).await, before);

    let right = json!({"method": "cash", "paper_number": "000123"});
    let (status, r) = act(&kit, &ben, &ramon, "no-card", right).await;
    assert_eq!((status, &r["paper_number"]), (StatusCode::OK, &Value::Null));
    let entry = &r["history"][0];
    assert_eq!(entry["old_value"]["paper_number"], "000132");
    assert_eq!(entry["new_value"]["cancelled_paper"], "000123");
    assert_eq!(paper(&leo, "000123").await, StatusCode::CONFLICT);
    assert_eq!(paper(&leo, "000132").await, StatusCode::OK, "never written");
}

/// Ramon has no card and shows the transfer for his booking once more, as if he had paid the difference.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_17_a_used_number_for_the_difference_needs_a_reason(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:52:00");
    let senior = Some(DiscountKind::Senior);
    let ramon = booked(&kit, "confirmed", "Ramon", 3, SEVEN, senior).await;
    let ben = kit.sign_in("Ben").await;
    let before = look(&kit, &ben, &ramon).await;
    let number = &before["payments"][0]["reference_number"];
    let mut body = json!({"method": "gcash", "reference_number": number});
    let (status, answer) = act(&kit, &ben, &ramon, "no-card", body.clone()).await;
    let used = json!([{"what": "number", "code": ramon, "day": "2027-03-03"}]);
    assert_eq!(
        (status, &answer["code"], &answer["data"]),
        (StatusCode::BAD_REQUEST, &json!("reason_needed"), &used)
    );
    assert_eq!(look(&kit, &ben, &ramon).await, before);

    body["reuse_reason"] = json!("Paid both in one transfer");
    let (status, r) = act(&kit, &ben, &ramon, "no-card", body).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let why = "select count(*) from activity_log where action = 'check_in.no_card' and reason = 'Paid both in one transfer'";
    assert_eq!(kit.count(why).await, 1);
}
