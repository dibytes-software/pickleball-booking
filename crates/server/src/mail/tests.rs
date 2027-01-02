//! The words, the look and the rules of the emails, as a person gets them.

use std::path::Path;

use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::look::escaped;
use super::testing::{Fake, Kind, Sent, approve, booked, files, letter, queued};
use super::{Letter, oldest_waiting, send_due};
use crate::testkit::{As, Kit, manila, written_in};
use crate::venues::tests::{Two, twins};

async fn sql(kit: &Kit, sql: &'static str) {
    sqlx::raw_sql(sql).execute(&kit.admin).await.expect(sql);
}

/// Everything that is due, also when it is more than one round.
async fn send_all(kit: &Kit) {
    files(kit).await;
    for _ in 0..5 {
        send_due(&kit.app).await.expect("job");
    }
}

fn part<'a>(mail: &'a Sent, name: &str) -> &'a str {
    mail.body[name].as_str().expect("text")
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_56_exactly_two_emails_for_sc_1(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:06");
    let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    queued(&kit, letter("checking", booking)).await;
    send_all(&kit).await;
    kit.at("2027-03-02 17:12");
    approve(&kit, booking).await;
    for at in ["2027-03-02 17:12", "2027-03-02 17:30", "2027-03-03 21:00"] {
        kit.at(at);
        send_all(&kit).await;
    }
    let sent = fake.sent();
    let subjects: Vec<_> = sent.iter().map(|m| part(m, "subject")).collect();
    assert_eq!(
        subjects,
        ["We are checking your payment", "Court 2 is yours"]
    );
    for mail in &sent {
        assert_eq!(mail.body["to"], json!(["ana@example.com"]));
        assert_eq!(mail.body["from"], "Test Courts <courts@example.com>");
        assert_eq!(mail.body["reply_to"], "desk@example.com");
    }
    let code: String = sqlx::query_scalar("select code from booking")
        .fetch_one(&kit.admin)
        .await
        .expect("code");
    let text = part(&sent[1], "text");
    for words in [
        "When: Wed 3 Mar, 7 to 8 PM",
        "Paid: ₱400.00",
        &format!("Booking code: {code}"),
        &format!("https://courts.example/booking#{code}."),
        "Your paper invoice waits for you at the counter.",
        "Reply to this email or call 0917 000 0000.",
    ] {
        assert!(text.contains(words), "{words} in {text}");
    }
}

/// Subjects and files of the emails about one booking, in the order they arrived.
fn arrived<'a>(sent: &'a [Sent], code: &str) -> Vec<(&'a str, Vec<&'a str>)> {
    let about = sent.iter().filter(|m| part(m, "text").contains(code));
    let seen = about.map(|mail| {
        let files = mail.body["attachments"].as_array().expect("files");
        let names = files.iter().filter_map(|file| file["filename"].as_str());
        (part(mail, "subject"), names.collect())
    });
    seen.collect()
}

async fn code_of(kit: &Kit, name: &str) -> String {
    sqlx::query_scalar("select code from booking where name = $1")
        .bind(name)
        .fetch_one(&kit.admin)
        .await
        .expect("code")
}

async fn rain(kit: &Kit, who: &As) {
    let (from, to) = (manila("2027-03-03 19:00"), manila("2027-03-03 21:00"));
    let mut block = json!({"court_ids": [2, 3], "starts_at": from, "ends_at": to});
    let look = kit.post("/api/staff/blocks/look", who, block.clone());
    block["seen"] = look.await.1["seen"].clone();
    block["reason"] = json!("rain");
    let (status, answer) = kit.post("/api/staff/blocks", who, block).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_34_a_paper_arrives_although_the_court_was_closed(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    fake.set(Kind::Down);
    kit.at("2027-03-02 17:10");
    let leo = booked(&kit, "to_check", "Leo", 3, &["2027-03-03 19:00"]).await;
    approve(&kit, leo).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12");
    let ana = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    approve(&kit, ana).await;
    // Mia buys at the counter and wants the email.
    let ben = kit.sign_in("Ben").await;
    let walk_in = json!({
        "court_id": 3, "hours": [manila("2027-03-03 20:00")], "name": "Mia", "email": "mia@example.com",
        "mobile": null, "method": "cash", "reference_number": null, "discount": null, "company": null, "paper": null,
    });
    let (status, answer) = kit.post("/api/staff/walk-ins", &ben, walk_in).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    send_all(&kit).await;
    kit.at("2027-03-02 17:13");
    rain(&kit, &ben).await;
    send_all(&kit).await;
    assert!(fake.asked() > 0 && fake.sent().is_empty());

    fake.set(Kind::Fine);
    for at in ["2027-03-02 17:40", "2027-03-02 19:00"] {
        kit.at(at);
        send_all(&kit).await;
    }
    let sent = fake.sent();
    assert_eq!(sent.len(), 6);
    for (name, subject, file) in [
        ("Leo", "Your payment receipt", "payment-receipt.pdf"),
        ("Ana Cruz", "Your invoice", "invoice-000042.pdf"),
        ("Mia", "Your invoice", "invoice-000043.pdf"),
    ] {
        let both = [(subject, vec![file]), ("We closed your court", vec![])];
        assert_eq!(arrived(&sent, &code_of(&kit, name).await), both, "{name}");
    }
    assert!(sent.iter().all(|m| !part(m, "html").contains("cid:")));
    let words = "The attached invoice of Tue 2 Mar, 5:12 PM is for the payment that we approved.";
    assert!(part(&sent[1], "text").contains(words));
}

/// The newest "Court 2 is yours" of this booking and the check-in screen name the same sum.
async fn without_card(kit: &Kit, fake: &Fake, ben: &As, name: &str, more: &str) {
    send_all(kit).await;
    let code = code_of(kit, name).await;
    let sent = fake.sent();
    let yours =
        |m: &&Sent| part(m, "subject").ends_with("yours") && part(m, "text").contains(&code);
    let text = part(sent.iter().rfind(yours).expect("approved"), "text");
    assert!(text.contains(&format!("you pay ₱{more} more")), "{text}");
    let form = json!({"code": code});
    let (_, door) = kit.post("/api/staff/check-in", ben, form).await;
    assert_eq!(door["card"]["to_pay_without"], more, "{name}: {door}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_missing_card_costs_the_same_in_the_email_and_at_the_door(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-03 17:00");
    kit.permit(41).await;
    let hours = ["2027-03-03 20:00", "2027-03-03 21:00"];
    let mia = booked(&kit, "to_check", "Mia", 4, &hours).await;
    let ramon = booked(&kit, "to_check", "Ramon", 2, &hours).await;
    sqlx::query(
        "with b as (update booking set discount_kind = 'senior', discount_id_number = 'S-1', before_vat = 714.29,
           discount = 142.86, vat = 0, total = 571.43 returning id)
         update payment set amount_due = 571.43 from b where booking_id = b.id",
    )
    .execute(&kit.admin)
    .await
    .expect("seniors");
    // Rain takes the first of Ramon's two hours before Ben approves.
    rain(&kit, &kit.sign_in("Ben").await).await;
    approve(&kit, mia).await;
    approve(&kit, ramon).await;

    kit.at("2027-03-03 20:55");
    let ben = kit.sign_in("Ben").await;
    without_card(&kit, &fake, &ben, "Mia", "228.57").await;
    without_card(&kit, &fake, &ben, "Ramon", "114.29").await;

    // The money for the lost hour goes back, and then the owner corrects the name on the invoice.
    let path = format!("/api/staff/bookings/{}", code_of(&kit, "Ramon").await);
    let back = json!({
        "to_settle_id": null, "amount": "285.72", "method": "gcash", "reference_number": "8800 1234",
        "refunded_on": "2027-03-03", "reason": "Rain closed the court",
    });
    let (status, answer) = kit.post(&format!("{path}/refund"), &ben, back).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let carla = kit.sign_in("Carla").await;
    let right = json!({"name": "Ramon", "company": null, "reason": "Wrong name"});
    let correct = format!("{path}/correct-invoice");
    let (status, record) = kit.post(&correct, &carla, right).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    let papers = record["documents"].as_array().expect("documents");
    assert_eq!(papers[papers.len() - 1]["total"], "285.71", "of 400.00");
    without_card(&kit, &fake, &ben, "Ramon", "114.29").await;
    let sent = fake.sent();
    let yours = |m: &&Sent| part(m, "subject").ends_with("yours");
    let text = part(sent.iter().rfind(yours).expect("corrected"), "text");
    for sum in ["Paid: ₱571.43", "Sent back: ₱285.72"] {
        assert!(text.contains(sum), "{sum} in {text}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_34_both_invoices_arrive_after_a_reversal(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    fake.set(Kind::Down);
    kit.at("2027-03-02 17:12");
    kit.permit(41).await;
    let ana = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    approve(&kit, ana).await;
    let code = code_of(&kit, "Ana Cruz").await;
    kit.at("2027-03-02 17:20");
    let carla = kit.sign_in("Carla").await;
    let reverse = format!("/api/staff/bookings/{code}/reverse");
    let why = json!({"reason": "Wrong payment"});
    let (status, answer) = kit.post(&reverse, &carla, why).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    kit.at("2027-03-02 17:30");
    approve(&kit, ana).await;
    // Ben sends the last one again. Nothing has changed since, so both of these are complete.
    let ben = kit.sign_in("Ben").await;
    let again = format!("/api/staff/bookings/{code}/send-again");
    let (status, answer) = kit.post(&again, &ben, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    send_all(&kit).await;
    assert!(fake.sent().is_empty());

    fake.set(Kind::Fine);
    kit.at("2027-03-02 19:00");
    send_all(&kit).await;
    let complete = (
        "Court 2 is yours",
        vec!["qr-code.png", "invoice-000043.pdf"],
    );
    let expected = [
        ("Your invoice", vec!["invoice-000042.pdf"]),
        ("We are checking your payment again", vec![]),
        complete.clone(),
        complete,
    ];
    assert_eq!(arrived(&fake.sent(), &code), expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_text_as_code_in_emails(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00");
    sql(
        &kit,
        "update court set name = '<b>Court 2</b>' where id = 2",
    )
    .await;
    let evil = "<script>alert('x')</script>";
    let names = [evil, "'; drop table booking; --", "=1+1", "\"><img src=x>"];
    for (hour, name) in (6..).zip(names) {
        let hour = format!("2027-03-02 {:02}:00", hour + 12);
        let booking = booked(&kit, "to_check", name, 2, &[&hour]).await;
        let waits = Letter {
            staff: Some(3),
            ..letter("waited_long", booking)
        };
        queued(&kit, waits).await;
        send_all(&kit).await;
        approve(&kit, booking).await;
        queued(&kit, letter("new_time", booking)).await;
    }
    let booking = booked(&kit, "rejected", "Ana", 3, &["2027-03-04 19:00"]).await;
    let data = json!({"reason": "other", "note": evil});
    queued(
        &kit,
        Letter {
            data,
            ..letter("not_accepted", booking)
        },
    )
    .await;
    let booking = booked(&kit, "no_court", "Ana", 4, &["2027-03-04 19:00"]).await;
    let data = json!({"reason": evil});
    queued(
        &kit,
        Letter {
            data,
            ..letter("closed_court", booking)
        },
    )
    .await;
    let list = Letter {
        kind: "todays_bookings",
        to: "ben@example.com",
        staff: Some(1),
        data: json!({"day": "2027-03-02"}),
        ..Default::default()
    };
    queued(&kit, list).await;
    send_all(&kit).await;

    let sent = fake.sent();
    assert_eq!(sent.len(), 4 * 3 + 3);
    for mail in &sent {
        let (html, subject) = (part(mail, "html"), part(mail, "subject"));
        for code in ["<script", "<img src=x", "<b>", "onerror"] {
            assert!(!html.contains(code), "{code} in {subject}");
        }
    }
    let list = sent.last().expect("list");
    for name in names {
        assert!(part(list, "html").contains(&escaped(name)), "{name}");
        assert!(part(list, "text").contains(name), "{name}");
    }
    let all: Vec<_> = sent.iter().map(|m| part(m, "html")).collect();
    let holding = all.iter().filter(|html| html.contains(&escaped(evil)));
    assert_eq!(holding.count(), 3 + 3, "shown as it was typed");
}

/// ₱500.00 came for ₱400.00, and half of the extra money went back. The other half is still on the To settle list.
#[sqlx::test(migrations = "../../migrations")]
async fn what_went_back_and_the_invoice_make_what_was_paid(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00");
    let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    approve(&kit, booking).await;
    sql(
        &kit,
        "update payment set amount_arrived = 500, refunded_total = 50",
    )
    .await;
    send_all(&kit).await;
    let sent = fake.sent();
    let text = part(sent.last().expect("yours"), "text");
    assert!(text.contains("Paid: ₱450.00\nSent back: ₱50.00"), "{text}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_single_writer_emails(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    // A change only queues. The words do not exist before the worker writes them, and the table has no place for them.
    let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    queued(&kit, letter("checking", booking)).await;
    approve(&kit, booking).await;
    assert_eq!(fake.asked(), 0);
    let places = "select count(*) from information_schema.columns where table_name = 'email'
        and column_name in ('subject', 'body', 'html', 'text')";
    assert_eq!(kit.count(places).await, 0);
    send_all(&kit).await;
    assert_eq!(fake.sent().len(), 2);

    // Only one file sends to Resend and one asks it, only one puts an email into the table, and only the worker sends.
    let knowing = ["config.rs", "mail/ask.rs", "mail/send.rs"];
    assert_eq!(written_in("resend_api_key"), knowing);
    assert!(!include_str!("ask.rs").contains(".post("));
    assert_eq!(written_in("insert into email "), ["mail/mod.rs"]);
    let sending = ["mail/mod.rs", "mail/send.rs", "worker.rs"];
    assert_eq!(written_in("send_due"), sending);
}

/// Kind, data, and the state the booking has by the time the email is due. Does it still go out?
const RULES: [(&str, &str, &str, bool); 20] = [
    ("new_link", "", "to_check", true),
    ("checking", "sent", "to_check", true),
    ("checking", "sent", "confirmed", true),
    ("checking", "sent", "rejected", false),
    ("checking", "sent", "no_court", false),
    ("checking", "slot_gone", "no_court", true),
    ("checking", "slot_gone", "confirmed", false),
    ("checking", "slot_gone", "refunded", false),
    ("checking", "taken_back", "to_check", true),
    ("checking", "taken_back", "no_court", true),
    ("checking", "taken_back", "rejected", false),
    ("checking", "reversed", "to_check", true),
    ("checking", "reversed", "rejected", true),
    ("yours", "", "confirmed", true),
    ("yours", "", "to_check", false),
    ("not_accepted", "", "rejected", true),
    ("not_accepted", "", "to_check", false),
    ("new_time", "", "confirmed", true),
    ("new_time", "", "refunded", false),
    ("money_back", "", "refunded", true),
];

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_no_longer_true_is_not_sent(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00");
    let mut expected = Vec::new();
    for (place, (kind, why, state, goes)) in (0..).zip(RULES) {
        let hour = format!("2027-03-06 {:02}:00", 6 + place / 5);
        let booking = booked(&kit, state, "Ana Cruz", 1 + place % 5, &[&hour]).await;
        let data = json!({"why": why});
        let id = queued(
            &kit,
            Letter {
                data,
                ..letter(kind, booking)
            },
        )
        .await;
        expected.push((id, format!("{kind} {why} {state}"), goes));
    }
    // Two of a kind wait: only the newer one leaves.
    let booking = booked(&kit, "confirmed", "Ana Cruz", 1, &["2027-03-07 08:00"]).await;
    for goes in [false, true] {
        let id = queued(&kit, letter("yours", booking)).await;
        expected.push((id, "two of a kind".into(), goes));
    }
    // Leo's court was closed, and he has his money back.
    let booking = booked(&kit, "refunded", "Leo", 1, &["2027-03-07 09:00"]).await;
    let id = queued(&kit, letter("closed_court", booking)).await;
    sqlx::query(
        "insert into to_settle (id, booking_id, payment_id, why, amount, created_at, closed_at, closed_how)
         select $1, booking_id, id, 'closed_court', 400, sent_at, sent_at, 'refund' from payment where booking_id = $2",
    )
    .bind(Uuid::now_v7())
    .bind(booking)
    .execute(&kit.admin)
    .await
    .expect("settled");
    expected.push((id, "closed court, answered".into(), false));
    for (person, goes) in [(1, false), (2, true)] {
        let id = queued(&kit, password(person, "reset")).await;
        expected.push((id, format!("password of {person}"), goes));
    }
    sql(
        &kit,
        "update staff set switched_off_at = created_at where id = 1",
    )
    .await;
    send_all(&kit).await;
    for (id, what, goes) in expected {
        let state: String = sqlx::query_scalar("select state from email where id = $1")
            .bind(id)
            .fetch_one(&kit.admin)
            .await
            .expect("state");
        assert_eq!(state, if goes { "sent" } else { "not_sent" }, "{what}");
        let arrived = fake.sent().iter().any(|m| m.key == id.to_string());
        assert_eq!(arrived, goes, "{what}");
    }
}

fn password(person: i32, purpose: &str) -> Letter<'static> {
    let link = "https://courts.example/staff/password#made-up";
    Letter {
        kind: "set_password",
        to: "ben@example.com",
        staff: Some(person),
        data: json!({"purpose": purpose, "link": link}),
        ..Default::default()
    }
}

/// All venues send through one account at Resend. One that has sent its share of a kind today waits with that kind. The
/// others do not wait, and neither do its own invoices, although strangers can cause any number of "checking".
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_one_venue_cannot_use_up_the_emails_of_the_others(db: PgPool) {
    let (mut first, mut second) = twins(db).await;
    let (at_first, at_second) = (
        Fake::start(&mut first).await,
        Fake::start(&mut second).await,
    );
    for kit in [&first, &second] {
        kit.at("2027-03-02 17:00");
        let booking = booked(kit, "to_check", "Ana Cruz", 2, &["2027-03-04 19:00"]).await;
        queued(kit, letter("checking", booking)).await;
        approve(kit, booking).await;
        queued(kit, password(1, "reset")).await;
        queued(kit, password(2, "invite")).await;
    }
    sql(
        &second,
        "insert into email (id, kind, state, data, created_at, sent_at)
           select gen_random_uuid(), kind, 'sent', data::jsonb, at, at from generate_series(1, 300),
             (values ('checking', '{}'), ('set_password', '{\"purpose\": \"reset\"}')) k(kind, data),
             (values (timestamptz '2027-03-02 12:00+08')) t(at)",
    )
    .await;
    let two = Two::of(first, second);
    let subjects = |fake: &Fake| -> Vec<String> {
        let all = fake.sent().into_iter();
        all.map(|mail| mail.body["subject"].as_str().expect("text").to_owned())
            .collect()
    };
    send_all(&two.first).await;
    send_all(&two.second).await;
    assert_eq!(subjects(&at_first).len(), 4);
    let left = subjects(&at_second);
    assert_eq!(left.len(), 2, "the invoice and the invitation: {left:?}");
    assert!(left.contains(&"Court 2 is yours".to_owned()), "{left:?}");

    // The link waits for the first free place. "We are checking your payment" is not sent any more.
    two.second.at("2027-03-03 11:59");
    send_all(&two.second).await;
    assert_eq!(subjects(&at_second).len(), 2);
    let waits = "select count(*) from email where state = 'waiting' and next_try_at = '2027-03-03 12:00+08'";
    assert_eq!(two.second.count(waits).await, 1);
    let dropped = "select count(*) from email where state = 'not_sent' and kind = 'checking'";
    assert_eq!(two.second.count(dropped).await, 1);
}

/// Somebody sends proofs with addresses that do not exist. Resend would pause the account of all venues.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_made_up_addresses_end_the_emails_that_strangers_cause_and_no_others(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00");
    for (lost, kind, day, sent) in [
        (4, "checking", "2027-03-03", 2),
        (1, "not_accepted", "2027-03-04", 1),
    ] {
        sqlx::query(
            "insert into email (id, kind, state, created_at, sent_at)
               select gen_random_uuid(), $2, 'did_not_arrive', t, t
               from generate_series(1, $1), (values (timestamptz '2027-03-02 12:00+08')) at(t)",
        )
        .bind(lost)
        .bind(kind)
        .execute(&kit.admin)
        .await
        .expect("lost");
        let hour = format!("{day} 19:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &[&hour]).await;
        queued(&kit, letter("checking", booking)).await;
        approve(&kit, booking).await;
        let before = fake.sent().len();
        send_all(&kit).await;
        assert_eq!(fake.sent().len() - before, sent, "{lost} more were lost");
    }
    // A clerk rejects two proofs. Only one address has worked before.
    for (first, day, sent) in [
        ("delivered", "2027-03-05", 1),
        ("not_sent", "2027-03-06", 0),
    ] {
        let hour = format!("{day} 19:00");
        let booking = booked(&kit, "rejected", "Ana Cruz", 2, &[&hour]).await;
        queued(&kit, letter("checking", booking)).await;
        sqlx::query("update email set state = $2, next_try_at = null where booking_id = $1")
            .bind(booking)
            .bind(first)
            .execute(&kit.admin)
            .await
            .expect("first email");
        let data = json!({"reason": "no_money", "note": null});
        let rejection = Letter {
            data,
            ..letter("not_accepted", booking)
        };
        queued(&kit, rejection).await;
        let before = fake.sent().len();
        send_all(&kit).await;
        assert_eq!(fake.sent().len() - before, sent, "the first was {first}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_password_link_is_not_kept_and_not_sent_too_late(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    let links = "select count(*) from email where data ? 'link'";
    kit.at("2027-03-02 09:00");
    queued(&kit, password(1, "reset")).await;
    assert_eq!(kit.count(links).await, 1);
    send_all(&kit).await;
    let text = fake.sent()[0].body["text"].to_string();
    assert!(text.contains("once, until Tue 2 Mar, 10:00 AM"), "{text}");
    assert_eq!(kit.count(links).await, 0);

    queued(&kit, password(2, "reset")).await;
    queued(&kit, password(3, "invite")).await;
    kit.at("2027-03-02 10:00");
    send_all(&kit).await;
    assert_eq!(fake.sent().len(), 2, "the reset link is dead by now");
    assert_eq!(kit.count(links).await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_watcher_sees_how_long_an_email_waits(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:00");
    let now = || kit.app.clock.now();
    assert_eq!(oldest_waiting(&kit.app.db, now()).await.expect("db"), None);
    queued(&kit, password(1, "reset")).await;
    kit.at("2027-03-02 17:31");
    let age = oldest_waiting(&kit.app.db, now()).await.expect("db");
    assert_eq!(age.expect("one waits").as_mins(), 31);
}

type Named = (&'static str, Uuid);

async fn last(kit: &Kit) -> Uuid {
    sqlx::query_scalar("select id from email order by id desc limit 1")
        .fetch_one(&kit.admin)
        .await
        .expect("id")
}

/// "Court 2 is yours" of a court that was closed before the email could leave.
async fn approved_then_closed(kit: &Kit, hour: &str) -> Uuid {
    let booking = booked(kit, "to_check", "Ana Cruz", 2, &[hour]).await;
    approve(kit, booking).await;
    sqlx::query("update booking set state = 'no_court' where id = $1")
        .bind(booking)
        .execute(&kit.admin)
        .await
        .expect("closed");
    last(kit).await
}

async fn to_players(kit: &Kit) -> Vec<Named> {
    let mut all = Vec::new();
    let mut place = 0;
    let mut hour = || {
        place += 1;
        format!("2027-03-06 {:02}:00", 6 + place)
    };
    for (name, why, state) in [
        ("checking", "sent", "to_check"),
        ("checking-slot-gone", "slot_gone", "no_court"),
        ("checking-taken-back", "taken_back", "to_check"),
        ("checking-taken-back-no-court", "taken_back", "no_court"),
        ("checking-reversed", "reversed", "to_check"),
    ] {
        let booking = booked(kit, state, "Ana Cruz", 2, &[&hour()]).await;
        let data = json!({"why": why});
        all.push((
            name,
            queued(
                kit,
                Letter {
                    data,
                    ..letter("checking", booking)
                },
            )
            .await,
        ));
    }
    let booking = booked(kit, "to_check", "Ana Cruz", 2, &[&hour()]).await;
    approve(kit, booking).await;
    all.push(("yours-before-the-permit", last(kit).await));
    let id = approved_then_closed(kit, &hour()).await;
    all.push(("yours-too-late-before-the-permit", id));
    kit.permit(41).await;
    let booking = booked(kit, "to_check", "Ramon Diaz", 3, &[&hour()]).await;
    sqlx::query(
        "with b as (update booking set discount_kind = 'senior', discount_id_number = 'S-1', before_vat = 357.14,
           discount = 71.43, vat = 0, total = 285.71 where id = $1 returning id)
         update payment set amount_due = 285.71 from b where booking_id = b.id",
    )
    .bind(booking)
    .execute(&kit.admin)
    .await
    .expect("senior");
    approve(kit, booking).await;
    sql(
        kit,
        "update payment set refunded_total = 50 where amount_due = 285.71",
    )
    .await;
    all.push(("yours-senior", last(kit).await));
    let id = approved_then_closed(kit, &hour()).await;
    all.push(("yours-too-late", id));
    queue_new_time(kit, &mut all, &hour()).await;

    let booking = booked(kit, "rejected", "Ana Cruz", 2, &[&hour()]).await;
    let data = json!({"reason": "no_money", "note": null});
    all.push((
        "not-accepted",
        queued(
            kit,
            Letter {
                data,
                ..letter("not_accepted", booking)
            },
        )
        .await,
    ));

    let booking = booked(kit, "no_court", "Leo Santos", 2, &[&hour()]).await;
    let data = json!({"reason": "rain"});
    all.push((
        "closed-court",
        queued(
            kit,
            Letter {
                data,
                ..letter("closed_court", booking)
            },
        )
        .await,
    ));
    let (keeps, loses) = (hour(), hour());
    let booking = booked(kit, "confirmed", "Mia Reyes", 2, &[&keeps, &loses]).await;
    sqlx::query("update booking_line set lost_at = $2 where booking_id = $1 and starts_at = $2")
        .bind(booking)
        .bind(jiff_sqlx::ToSqlx::to_sqlx(manila(&loses)))
        .execute(&kit.admin)
        .await
        .expect("lost");
    let data = json!({"reason": "rain", "hours": [manila(&loses)]});
    all.push((
        "closed-court-in-part",
        queued(
            kit,
            Letter {
                data,
                ..letter("closed_court", booking)
            },
        )
        .await,
    ));
    all
}

async fn queue_new_time(kit: &Kit, all: &mut Vec<Named>, hour: &str) {
    let booking = booked(kit, "to_check", "Ana Cruz", 4, &[hour]).await;
    approve(kit, booking).await;
    let now = kit.app.clock.now();
    let mut db = kit.app.db.acquire().await.expect("db");
    crate::bookings::new_door_code(&mut db, now, booking)
        .await
        .expect("code");
    all.push(("new-time", queued(kit, letter("new_time", booking)).await));
    all.push(("new-link", queued(kit, letter("new_link", booking)).await));

    let back = rules::amounts(rules::Money::from(400), None);
    let memo = crate::sales::credit_memo(&mut db, now, booking, &back, "Rain").await;
    let memo = memo.expect("memo").expect("there is an invoice");
    let data =
        json!({"amount": "400.00", "reference_number": "9876 543 210987", "method": "gcash"});
    let money = Letter {
        data,
        document: Some(memo.id),
        ..letter("money_back", booking)
    };
    all.push(("money-back", queued(kit, money).await));
}

async fn to_staff(kit: &Kit) -> Vec<Named> {
    let mut all = Vec::new();
    for (court, hour, name) in [
        (1, 19, "Ana Cruz"),
        (2, 19, "Leo Santos"),
        (1, 20, "Ramon Diaz"),
    ] {
        booked(
            kit,
            "confirmed",
            name,
            court,
            &[&format!("2027-03-02 {hour}:00")],
        )
        .await;
    }
    let booking = booked(kit, "to_check", "Mia Reyes", 3, &["2027-03-02 20:00"]).await;
    let to_carla = |kind, data| Letter {
        kind,
        to: "carla@example.com",
        staff: Some(3),
        data,
        ..Default::default()
    };
    let waits = Letter {
        booking: Some(booking),
        ..to_carla("waited_long", Value::Null)
    };
    let changed =
        "Carla changed the GCash number from 0917 000 0001 to 0917 000 0003 on Tue 2 Mar, 5:12 PM.";
    let invited = "Carla invited Ben as a clerk on Tue 2 Mar, 5:12 PM.";
    let trouble = "The nightly check found an entry of the activity log that was changed. Look at it before you do anything else.";
    for (name, letter) in [
        (
            "todays-bookings",
            to_carla("todays_bookings", json!({"day": "2027-03-02"})),
        ),
        ("waited-long", waits),
        (
            "account-changed",
            to_carla("account_changed", json!({"what": changed})),
        ),
        (
            "account-changed-staff",
            to_carla("account_changed", json!({"what": invited})),
        ),
        ("trouble", to_carla("trouble", json!({"what": trouble}))),
        ("set-password-invite", password(1, "invite")),
        ("set-password-reset", password(2, "reset")),
    ] {
        all.push((name, queued(kit, letter).await));
    }
    all
}

/// Words that the glossary replaces, and signs that DESIGN.md does not want.
const AVOID: &[&str] = &[
    "!",
    "reservation",
    "slip",
    "ticket",
    "verif",
    "decline",
    "appointment",
    "token",
    "manual booking",
    "maintenance",
    "validat",
    "pending",
    "suspense",
    "official receipt",
    "void",
    "license",
    "admin",
    "user",
];

fn check_words(name: &str, mail: &Sent) {
    let (html, text) = (part(mail, "html"), part(mail, "text"));
    let small = text.to_lowercase();
    for word in AVOID {
        assert!(!small.contains(word), "\"{word}\" in {name}: {text}");
    }
    for outside in ["src=\"http", "url(", "<link", "<script", "@import"] {
        assert!(!html.contains(outside), "{outside} in {name}");
    }
    let shown = html.contains("cid:door-code");
    let comes = mail.body["attachments"].to_string().contains("door-code");
    assert_eq!(shown, comes, "the QR code of {name}");
}

/// The email as a page that a browser can show, with its picture inside.
fn as_page(mail: &Sent) -> String {
    let files = mail.body["attachments"].as_array().expect("files");
    let picture = files.iter().find(|f| f["content_id"] == "door-code");
    let picture = picture
        .and_then(|f| f["content"].as_str())
        .unwrap_or_default();
    part(mail, "html").replace("cid:door-code", &format!("data:image/png;base64,{picture}"))
}

/// Each email once. The pages land in target/emails, where CI picks them up for people to look at.
#[sqlx::test(migrations = "../../migrations")]
async fn every_email_in_calm_words(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:12");
    let mut all = to_players(&kit).await;
    all.extend(to_staff(&kit).await);
    send_all(&kit).await;
    let sent = fake.sent();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/emails");
    std::fs::create_dir_all(&folder).expect("folder");
    let mut page = String::from(
        "<!DOCTYPE html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\">
         <title>All emails</title><style>body{display:flex;flex-wrap:wrap;gap:24px;font:14px sans-serif}
         iframe{display:block;width:600px;height:1200px;border:1px solid gray}</style>",
    );
    for (name, id) in all {
        let mail = sent.iter().find(|m| m.key == id.to_string());
        let mail = mail.unwrap_or_else(|| panic!("{name} was not sent"));
        check_words(name, mail);
        let html = as_page(mail);
        std::fs::write(folder.join(format!("{name}.html")), &html).expect("page");
        std::fs::write(folder.join(format!("{name}.txt")), part(mail, "text")).expect("text");
        let (subject, html) = (escaped(part(mail, "subject")), escaped(&html));
        page +=
            &format!("<section>{name}: {subject}<iframe srcdoc=\"{html}\"></iframe></section>\n");
    }
    std::fs::write(folder.join("all.html"), page).expect("page");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_paper_of_an_email_that_is_sent_again_says_reprint(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:12");
    kit.permit(41).await;
    let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
    approve(&kit, booking).await;
    send_all(&kit).await;
    let paper: Uuid = sqlx::query_scalar("select id from sales_document")
        .fetch_one(&kit.admin)
        .await
        .expect("invoice");
    let again = Letter {
        document: Some(paper),
        data: json!({"reprint": true}),
        ..letter("yours", booking)
    };
    queued(&kit, again).await;
    send_all(&kit).await;
    let sent = fake.sent();
    assert_eq!(sent.len(), 2);
    for (mail, copy) in sent.iter().zip([false, true]) {
        let file = &mail.body["attachments"][1];
        let pdf = crate::sales::pdf(&kit.app, paper, copy).await.expect("pdf");
        assert_eq!(file["filename"], "invoice-000042.pdf");
        assert_eq!(file["content"], STANDARD.encode(pdf));
        assert_eq!(part(mail, "text").contains("marked REPRINT"), copy);
    }
}
