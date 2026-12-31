//! Finding a booking, correcting who it belongs to, and sending the last email again.

use std::time::{Duration, Instant};

use super::check_in::{qr, scan};
use super::*;

/// The codes of one page, and where the next begins.
async fn find(kit: &Kit, who: &As, question: Value) -> (Vec<String>, Option<String>) {
    let (status, page) = kit.post("/api/staff/bookings/find", who, question).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let rows = page["rows"].as_array().expect("rows").iter();
    let code = |row: &Value| row["code"].as_str().expect("code").to_owned();
    (
        rows.map(code).collect(),
        page["next"].as_str().map(str::to_owned),
    )
}

/// Bookings of 100 days, 50 a day, by people called Player 1, Player 2 and so on.
async fn five_thousand(kit: &Kit) {
    sqlx::raw_sql(
        "insert into booking (id, code, state, channel, name, email, email_key, mobile, mobile_key, court_id, starts_at,
           ends_at, play_day, listed, before_vat, discount, vat, total, made_at)
         select gen_random_uuid(), 'P' || n, 'confirmed', 'online', 'Player ' || n, 'p' || n || '@example.com',
           'p' || n || '@example.com', '+63918' || lpad(n::text, 7, '0'), '63918' || lpad(n::text, 7, '0'), 1 + n % 5,
           at, at + interval '1 hour', (at at time zone 'Asia/Manila')::date, 400, 357.14, 0, 42.86, 400, at
         from generate_series(1, 5000) n, lateral (
           select timestamptz '2026-12-01 06:00+08' + n / 50 * interval '1 day' + n % 50 / 5 * interval '1 hour') t(at);
         insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, arrived_on, sent_at)
         select gen_random_uuid(), id, 'gcash', 'REF ' || code, 'REF' || code, 400, play_day, made_at from booking;
         analyze booking; analyze payment",
    )
    .execute(&kit.admin)
    .await
    .expect("5,000 bookings");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_27_one_among_five_thousand(db: PgPool) {
    let kit = Kit::venue(db).await;
    five_thousand(&kit).await;
    kit.at("2027-03-03 17:00:00");
    let ana = booked(
        &kit,
        "confirmed",
        "Ana Cruz",
        2,
        &["2027-03-03 19:00"],
        None,
    )
    .await;
    let ben = kit.sign_in("Ben").await;
    let small = ana.to_lowercase().replace('-', "");
    let reference = format!("gc{small}");
    for part in [
        "Ana Cruz",
        "a cru",
        "cr",
        "0917 123 4567",
        "+639171234567",
        "123-4567",
        &ana,
        &small,
        &reference,
    ] {
        let begun = Instant::now();
        let (found, next) = find(&kit, &ben, json!({"q": part})).await;
        assert!(begun.elapsed() < Duration::from_secs(1), "{part}");
        assert_eq!((found, next), (vec![ana.clone()], None), "{part}");
    }
    for (nobody, day) in [
        ("%", None),
        ("_", None),
        ("Anna", None),
        ("\\", None),
        ("ana", Some("2027-03-04")),
    ] {
        let question = json!({"q": nobody, "day": day});
        assert_eq!(find(&kit, &ben, question).await.0, [""; 0], "{nobody}");
    }
    assert_eq!(
        find(&kit, &ben, json!({"q": "ana", "day": "2027-03-03"}))
            .await
            .0,
        [ana]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn long_lists_come_in_pages(db: PgPool) {
    let kit = Kit::venue(db).await;
    five_thousand(&kit).await;
    kit.at("2027-03-03 17:30:00");
    let ana = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    booked(&kit, "held", "Leo", 3, &["2027-03-03 18:00"], None).await;
    sqlx::raw_sql("update booking set state = 'ran_out' where name = 'Leo'")
        .execute(&kit.admin)
        .await
        .expect("ran out");
    let ben = kit.sign_in("Ben").await;
    // Without a question: what is nearest to now.
    let (first, next) = find(&kit, &ben, json!({})).await;
    assert_eq!((first.len(), &first[0]), (50, &ana));
    let next = next.expect("a second page");
    let (second, _) = find(&kit, &ben, json!({"after": next})).await;
    assert!(second.iter().all(|code| !first.contains(code)));
    // The last of 100 pages is the end.
    let (rows, next) = find(
        &kit,
        &ben,
        json!({"q": "player", "after": "1804000000.4950"}),
    )
    .await;
    assert_eq!((rows.len(), next), (50, None));
    // A day from its first hour on, and nobody is shown whose hold ran out.
    let (day, next) = find(&kit, &ben, json!({"day": "2027-03-03"})).await;
    assert_eq!((day.len(), next.is_some()), (50, true));
    let (rest, next) = find(
        &kit,
        &ben,
        json!({"day": "2027-03-03", "after": next.expect("next")}),
    )
    .await;
    assert_eq!((rest, next), (vec![ana], None));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_28_a_mistyped_address_and_the_email_again(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    let wrong = json!({"name": "A", "email": "ana@", "mobile": "12"});
    let (status, answer) = act(&kit, &ben, &code, "contact", wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["fields"].as_object().map(|f| f.len()), Some(3));

    let right = json!({"name": "Ana", "email": "Ana@courts.example", "mobile": "0917 123 4568"});
    let (status, r) = act(&kit, &ben, &code, "contact", right).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(
        (&r["email"], &r["mobile"]),
        (&json!("Ana@courts.example"), &json!("09171234568"))
    );
    let entry = &r["history"][0];
    assert_eq!(
        entry["sentence"],
        "Contact corrected: corrected email, mobile, email from a…@example.com to A…@courts.example, mobile from …567 to …568, new private link"
    );
    // The keys went along.
    let (found, _) = find(&kit, &ben, json!({"q": "09171234568"})).await;
    assert_eq!((found.len(), &found[0]), (1, &code));

    let (status, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    // The new private link went out by itself in between.
    let again = &r["emails"][2];
    assert_eq!(
        (&again["kind"], &again["to"]),
        (&json!("yours"), &json!("Ana@courts.example"))
    );
    let reprint =
        "select count(*) from email where data->'reprint' = 'true' and document_id is not null
        and to_address = 'Ana@courts.example'";
    assert_eq!(kit.count(reprint).await, 1);

    let nobody = json!({"name": "Ana", "email": null, "mobile": null});
    let (status, _) = act(&kit, &ben, &code, "contact", nobody).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "no address");
}

/// The new time was the last email. It goes out again, but a corrected address first needs the invoice.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_28_the_new_time_and_a_mistyped_address(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    let place = json!({"court_id": 3, "hours": [manila("2027-03-03 19:00")]});
    let (status, r) = act(&kit, &ben, &code, "move", place).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let (_, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(r["emails"][2]["kind"], "new_time");

    let right = json!({"name": "Ana", "email": "ana@courts.example", "mobile": "0917 123 4567"});
    act(&kit, &ben, &code, "contact", right).await;
    let (_, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(r["emails"][3]["kind"], "new_link");
    assert_eq!(r["emails"][4]["kind"], "yours");
    let second_copy = "select count(*) from email e join sales_document d on d.id = e.document_id
        where e.to_address = 'ana@courts.example' and d.number = 42 and e.data->'reprint' = 'true'";
    assert_eq!(kit.count(second_copy).await, 1);
}

/// The private link that the emails of this booking carry now.
async fn private_link(kit: &Kit, code: &str) -> As {
    let secret: Vec<u8> = sqlx::query_scalar("select link_secret from booking where code = $1")
        .bind(code)
        .fetch_one(&kit.admin)
        .await
        .expect("a link");
    As::Link(crate::auth::link_text(code, &secret))
}

/// Whoever reads the mail at the wrong address has the link and the QR code, and both stop working.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_28_a_corrected_address_gets_a_new_private_link(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:50:00");
    let code = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    let (old_link, old_qr) = (private_link(&kit, &code).await, qr(&kit, &code).await);
    let correct = |email: Value, mobile: &str| {
        let form = json!({"name": "Ana", "email": email, "mobile": mobile});
        act(&kit, &ben, &code, "contact", form)
    };
    let links = "select count(*) from email where kind = 'new_link'";

    // The same address and a new mobile number change nothing about the link.
    let (status, r) = correct(json!("ANA@example.com"), "0917 123 4568").await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(kit.get("/api/booking", &old_link).await.0, StatusCode::OK);
    assert_eq!(qr(&kit, &code).await, old_qr);

    // An address that is only taken away was wrong too. Nobody gets the new link.
    let (status, r) = correct(Value::Null, "0917 123 4568").await;
    assert_eq!(status, StatusCode::OK, "{r}");
    for path in ["/api/booking", "/api/booking/qr.png"] {
        assert_eq!(kit.get(path, &old_link).await.0, StatusCode::GONE, "{path}");
    }
    assert_eq!(scan(&kit, &ben, &old_qr).await["answer"], "replaced");
    assert_eq!(kit.count(links).await, 0);

    let (status, r) = correct(json!("ana@courts.example"), "0917 123 4568").await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let mail = &r["emails"].as_array().expect("emails")[1];
    assert_eq!(
        (&mail["kind"], &mail["to"]),
        (&json!("new_link"), &json!("ana@courts.example"))
    );
    let replaced = json!({
        "code": "link_replaced",
        "message": "This link was replaced. The new one is in the email to the corrected address. No email? Ask at the desk.",
    });
    for path in ["/api/booking", "/api/booking/qr.png"] {
        let answer = kit.get(path, &old_link).await;
        assert_eq!(answer, (StatusCode::GONE, replaced.clone()), "{path}");
    }
    let new_link = private_link(&kit, &code).await;
    let (status, booking) = kit.get("/api/booking", &new_link).await;
    assert_eq!((status, &booking["code"]), (StatusCode::OK, &json!(code)));
    // A link that never was one is still only not found.
    let edited = As::Link(crate::auth::link_text(&code, &[7; 32]));
    let answer = kit.get("/api/booking", &edited).await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);

    let said = &scan(&kit, &ben, &old_qr).await["sentence"];
    assert_eq!(said, "This code was replaced");
    let new_qr = qr(&kit, &code).await;
    assert_eq!(scan(&kit, &ben, &new_qr).await["answer"], "in");

    // A second mistake: the first link still says that it was replaced.
    correct(json!("ana@example.org"), "0917 123 4568").await;
    for link in [&old_link, &new_link] {
        let (status, _) = kit.get("/api/booking", link).await;
        assert_eq!(status, StatusCode::GONE);
    }
    assert_eq!(kit.count(links).await, 2);
    // Nothing about a link stands in the log.
    let log = "select count(*) from activity_log where new_value->>'new_private_link' = 'true'";
    assert_eq!(kit.count(log).await, 3);
}

/// Before any proof there is no email that could go out again, but the new link needs one.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_28_a_corrected_address_while_the_court_is_held(db: PgPool) {
    let kit = Kit::venue(db).await;
    let code = booked(&kit, "held", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    // No email went out, so only the player has the link, and is paying right now.
    let hers = private_link(&kit, &code).await;
    let nobody = json!({"name": "Ana", "email": null, "mobile": "0917 123 4567"});
    let (status, r) = act(&kit, &ben, &code, "contact", nobody).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(kit.get("/api/booking", &hers).await.0, StatusCode::OK);

    let right = json!({"name": "Ana", "email": "ana@courts.example", "mobile": "0917 123 4567"});
    let (status, r) = act(&kit, &ben, &code, "contact", right).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let (status, r) = act(&kit, &ben, &code, "send-again", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let kinds = r["emails"].as_array().expect("emails").iter();
    let kinds: Vec<_> = kinds.map(|mail| &mail["kind"]).collect();
    assert_eq!(kinds, ["new_link", "new_link"]);
    assert_eq!(kit.count("select count(*) from door_code").await, 0);
}

/// Paid while there was no address, or the address went before the email did. The next address gets the invoice.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_28_an_invoice_that_reached_nobody_goes_to_the_first_address(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    for (court, emails_before) in [
        (2, "delete from email"),
        (3, "update email set state = 'not_sent', next_try_at = null"),
    ] {
        let code = booked(&kit, "confirmed", "Ana", court, &["2027-03-03 19:00"], None).await;
        for (email, kinds) in [
            (Value::Null, "[]"),
            (json!("ana@courts.example"), "[yours]"),
        ] {
            sqlx::query(emails_before)
                .execute(&kit.admin)
                .await
                .expect("emails");
            let form = json!({"name": "Ana", "email": email, "mobile": null});
            let (status, r) = act(&kit, &ben, &code, "contact", form).await;
            assert_eq!(status, StatusCode::OK, "{r}");
            let waiting: String = sqlx::query_scalar(
                "select format('[%s]', string_agg(e.kind, ', ')) from email e join booking b on b.id = e.booking_id
                 where b.code = $1 and e.state = 'waiting'",
            )
            .bind(&code)
            .fetch_one(&kit.admin)
            .await
            .expect("kinds");
            assert_eq!(waiting, kinds, "{emails_before}");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_idempotent_retry_of_sending_an_email_again(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, &["2027-03-03 19:00"], None).await;
    let ben = kit.sign_in("Ben").await;
    let path = format!("/api/staff/bookings/{code}/send-again");
    let key = Uuid::now_v7();
    let post = axum::http::Method::POST;
    let send = || kit.send(post.clone(), &path, &ben, key, Value::Null);
    let (one, two) = tokio::join!(send(), send());
    assert_eq!(one.0, StatusCode::OK, "{}", one.1);
    assert_eq!(one, two);
    let again = "select count(*) from email where data->'reprint' = 'true'";
    assert_eq!(kit.count(again).await, 1);
}
