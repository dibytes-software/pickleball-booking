//! Security re-check of the new private link (#165), the list of discounts (#166) and the missing card after goodwill
//! (#164). Attacks, never merged. Tests with "rest" in the name are expected to be red: they show what stays open.

use axum::body::Body;
use axum::http::Method;
use futures_util::future::{join, join_all};

use super::check_in::{qr, scan};
use super::*;
use crate::auth;
use crate::mail::testing::{Fake, Kind, files, letter, minutes, queued};
use crate::routes::{self, Who};

const SEVEN: &[&str] = &["2027-03-03 19:00"];

async fn secret(kit: &Kit, code: &str) -> Vec<u8> {
    sqlx::query_scalar("select link_secret from booking where code = $1")
        .bind(code)
        .fetch_one(&kit.admin)
        .await
        .expect("a link")
}

async fn id_of(kit: &Kit, code: &str) -> Uuid {
    sqlx::query_scalar("select id from booking where code = $1")
        .bind(code)
        .fetch_one(&kit.admin)
        .await
        .expect("a booking")
}

/// The tables in which this secret stands, as bytes or as the text of a link.
async fn stands_in(kit: &Kit, secret: &[u8]) -> Vec<String> {
    let hex: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
    let tables: Vec<String> = sqlx::query_scalar(
        "select tablename::text from pg_tables where schemaname = 'public' order by 1",
    )
    .fetch_all(&kit.admin)
    .await
    .expect("tables");
    let mut found = Vec::new();
    for table in tables {
        let sql = format!(
            "select count(*) from \"{table}\" t where strpos(t::text, $1) > 0 or strpos(t::text, $2) > 0"
        );
        let rows: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(&hex)
            .bind(auth::as_text(secret))
            .fetch_one(&kit.admin)
            .await
            .expect("count");
        if rows > 0 {
            found.push(table);
        }
    }
    found
}

/// Ana books for real, so that the saved answer with her link is there too.
async fn ana_books(kit: &Kit) -> (String, As) {
    let (status, answer) = kit.post("/api/bookings", &As::Player, kit.ana(SEVEN)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let link = answer["link"].as_str().expect("link");
    let link = link.split_once('#').expect("private").1.to_owned();
    let code = answer["booking"]["code"].as_str().expect("code").to_owned();
    (code, As::Link(link))
}

fn contact(email: Value) -> Value {
    json!({"name": "Ana Cruz", "email": email, "mobile": "0917 123 4567"})
}

/// Every address that takes a private link, taken from the list of the program itself.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_every_address_refuses_the_old_one_in_the_same_words(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (code, old) = ana_books(&kit).await;
    let ben = kit.sign_in("Ben").await;
    let right = contact(json!("ana@courts.example"));
    let (status, record) = act(&kit, &ben, &code, "contact", right).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    let mut seen = 0;
    for (method, path, who) in routes::all(&kit.app).list {
        if who != Who::BookingLink {
            continue;
        }
        seen += 1;
        let path = path.replace("{id}", &Uuid::now_v7().to_string());
        let (status, answer) = kit
            .send(method.clone(), &path, &old, Uuid::now_v7(), Value::Null)
            .await;
        assert_eq!(status, StatusCode::GONE, "{method} {path}: {answer}");
        let words = answer.to_string();
        assert_eq!(answer.as_object().map(|o| o.len()), Some(2), "{words}");
        for private in ["Ana", "@", "Court 2", "0917", &code] {
            assert!(!words.contains(private), "{path} says {private}: {words}");
        }
    }
    println!("{seen} addresses take a private link");
    assert!(seen >= 4);
}

/// Where the old and the new secret stand after a correction, after deleting the person, and what is left then.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_the_secrets_stand_nowhere_else(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (code, old_link) = ana_books(&kit).await;
    let old = secret(&kit, &code).await;
    let ben = kit.sign_in("Ben").await;
    let (_, record) = act(
        &kit,
        &ben,
        &code,
        "contact",
        contact(json!("ana@courts.example")),
    )
    .await;
    let new = secret(&kit, &code).await;
    assert_ne!(old, new);
    for one in [&old, &new] {
        assert!(!record.to_string().contains(&auth::as_text(one)));
    }
    println!("old: {:?}", stands_in(&kit, &old).await);
    println!("new: {:?}", stands_in(&kit, &new).await);
    assert_eq!(stands_in(&kit, &new).await, ["booking"]);
    // The saved answer to her own request, for 24 hours. It opens nothing any more.
    assert_eq!(stands_in(&kit, &old).await, ["booking", "request"]);

    let carla = kit.sign_in_with_codes("Carla").await;
    let person = json!({"email": "ana@courts.example", "mobile": null});
    let (status, answer) = kit.post("/api/staff/privacy/delete", &carla, person).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for one in [&old, &new] {
        assert_eq!(stands_in(&kit, one).await, [""; 0], "after deleting Ana");
    }
    let answer = kit.get("/api/booking", &old_link).await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);
}

/// Six months after play the nightly clean-up takes the old links too, also when the address was taken away before.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_the_clean_up_takes_the_old_ones(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 10:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let other = booked(&kit, "confirmed", "Mia", 3, SEVEN, None).await;
    let ben = kit.sign_in("Ben").await;
    let mut all = Vec::new();
    for (code, last) in [(&code, json!("ana@example.org")), (&other, Value::Null)] {
        all.push(secret(&kit, code).await);
        for email in [json!("ana@courts.example"), last] {
            let form = json!({"name": "Ana", "email": email, "mobile": null});
            let (status, answer) = act(&kit, &ben, code, "contact", form).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            all.push(secret(&kit, code).await);
        }
    }
    kit.at("2027-09-05 03:00:00");
    crate::people::settings::clean_up(&kit.app)
        .await
        .expect("clean-up");
    for one in &all {
        assert_eq!(stands_in(&kit, one).await, [""; 0]);
    }
}

/// The approval is reversed, the address corrected, and the payment approved again. The first QR code stays dead.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_the_old_qr_code_after_a_reversal(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:45:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let old = qr(&kit, &code).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let why = json!({"reason": "The money was not there"});
    let (status, answer) = act(&kit, &carla, &code, "reverse", why).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let form = json!({"name": "Ana", "email": "ana@courts.example", "mobile": null});
    act(&kit, &ben, &code, "contact", form).await;
    let said = scan(&kit, &ben, &old).await;
    println!("before the second approval: {}", said["sentence"]);
    assert_ne!(said["answer"], "in");
    let payment: Uuid = sqlx::query_scalar("select id from payment")
        .fetch_one(&kit.admin)
        .await
        .expect("payment");
    let yes = json!({"amount_arrived": "400.00", "reuse_reason": null});
    let path = format!("/api/staff/payments/{payment}/approve");
    let (status, answer) = kit.post(&path, &ben, yes).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(scan(&kit, &ben, &old).await["answer"], "replaced");
    let new = qr(&kit, &code).await;
    assert_eq!(scan(&kit, &ben, &new).await["answer"], "in");
}

/// Ben corrects the address in the very moment in which an email leaves, 20 times. The new link never goes to the old
/// address.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_corrected_while_the_email_leaves(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    let ben = kit.sign_in("Ben").await;
    let mut news = Vec::new();
    for n in 0..20_i32 {
        let hour = format!("2027-03-{:02} {:02}:00", 4 + n / 10, 8 + n % 10);
        let code = booked(&kit, "to_check", "Ana", 2, &[&hour], None).await;
        queued(&kit, letter("checking", id_of(&kit, &code).await)).await;
        let form = json!({"name": "Ana", "email": "ana@courts.example", "mobile": null});
        let later = async {
            tokio::time::sleep(std::time::Duration::from_micros(n as u64 * 400)).await;
            act(&kit, &ben, &code, "contact", form).await
        };
        let (sent, corrected) = join(crate::mail::send_due(&kit.app), later).await;
        sent.expect("job");
        assert_eq!(corrected.0, StatusCode::OK, "{}", corrected.1);
        news.push(auth::as_text(&secret(&kit, &code).await));
    }
    minutes(&kit, "2027-03-01 09:01", 0..20).await;
    let (mut to_old, mut to_new) = (0, 0);
    for mail in fake.sent() {
        let words = mail.body.to_string();
        let holds_new = news.iter().any(|link| words.contains(link));
        if mail.body["to"] == json!(["ana@example.com"]) {
            to_old += 1;
            assert!(!holds_new, "the new link went to the old address");
        } else {
            to_new += usize::from(holds_new);
        }
    }
    println!(
        "{to_old} emails to the old address without a new link, {to_new} to the new one with it"
    );
    assert!(to_new >= 20);
}

/// Resend was down for a while. Ben takes the wrong address away, because Ana has no email. Then the email leaves.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_rest_a_waiting_email_goes_to_an_address_that_was_taken_away(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let fake = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    files(&kit).await;
    fake.set(Kind::Down);
    minutes(&kit, "2027-03-02 17:00", 0..2).await;
    let ben = kit.sign_in("Ben").await;
    let (status, record) = act(&kit, &ben, &code, "contact", contact(Value::Null)).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    assert_eq!(record["email"], Value::Null);
    fake.set(Kind::Fine);
    minutes(&kit, "2027-03-02 17:02", 0..90).await;
    let link = auth::as_text(&secret(&kit, &code).await);
    let sent: Vec<_> = fake
        .sent()
        .iter()
        .map(|mail| {
            let files = mail.body["attachments"].as_array().map_or(0, Vec::len);
            let with_link = mail.body.to_string().contains(&link);
            (mail.body["to"][0].clone(), with_link, files)
        })
        .collect();
    assert!(
        sent.is_empty(),
        "(to, with the link that works, files): {sent:?}"
    );
}

/// The address is taken away, and no new one is there. What the person at that address can still do.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_rest_an_address_taken_away_keeps_its_link(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:50:00");
    let senior = Some(DiscountKind::Senior);
    let code = booked(&kit, "confirmed", "Ramon", 2, SEVEN, senior).await;
    files(&kit).await;
    let old = As::Link(auth::link_text(&code, &secret(&kit, &code).await));
    let ben = kit.sign_in("Ben").await;
    let form = json!({"name": "Ramon", "email": null, "mobile": null});
    act(&kit, &ben, &code, "contact", form).await;
    let (page, answer) = kit.get("/api/booking", &old).await;
    let paper = answer["documents"][0]["id"].as_str().unwrap_or("none");
    let (invoice, _) = kit
        .get(&format!("/api/booking/documents/{paper}"), &old)
        .await;
    let (picture, _) = kit.get("/api/booking/qr.png", &old).await;
    let door = scan(&kit, &ben, &qr(&kit, &code).await).await["answer"].clone();
    assert_ne!(
        [page, invoice, picture],
        [StatusCode::OK; 3],
        "page, invoice and QR code still open, and the door says {door}"
    );
}

/// The first email named the booking code. It still counts at the door after the address was corrected.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_link_rest_the_typed_code_after_a_correction(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:50:00");
    let code = booked(&kit, "confirmed", "Ana", 2, SEVEN, None).await;
    let ben = kit.sign_in("Ben").await;
    let form = json!({"name": "Ana", "email": "ana@courts.example", "mobile": null});
    act(&kit, &ben, &code, "contact", form).await;
    let stranger = scan(&kit, &ben, &code).await;
    let hers = scan(&kit, &ben, &qr(&kit, &code).await).await;
    assert_ne!(
        stranger["answer"], "in",
        "the stranger hears {}, and then Ana with the new QR code {}",
        stranger["sentence"], hers["sentence"]
    );
}

/// A stolen session of the owner, without any code. The list is closed. The bookings list and the page of each booking
/// are not.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_l9_rest_the_same_id_numbers_one_by_one(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 17:00:00");
    for (court, name) in [(1, "Ana"), (2, "Ramon"), (3, "Leo")] {
        let senior = Some(DiscountKind::Senior);
        booked(&kit, "confirmed", name, court, SEVEN, senior).await;
    }
    files(&kit).await;
    let stolen = kit.sign_in("Carla").await;
    let file = async |list: &str| {
        let path = format!("/api/staff/downloads/{list}.csv?from=2027-03-01&to=2027-03-31");
        let request = kit.request(Method::GET, &path, &stolen, Uuid::now_v7());
        let answer = kit.raw(request.body(Body::empty()).expect("request")).await;
        (answer.0, String::from_utf8(answer.1).expect("text"))
    };
    let (status, words) = file("discounts").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{words}");
    for list in ["sales", "bookings", "payments", "log"] {
        let (status, words) = file(list).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!words.contains("SC-12345"), "{list}: {words}");
    }
    let (_, bookings) = file("bookings").await;
    let mut lines = csv::Reader::from_reader(bookings.trim_start_matches('\u{feff}').as_bytes());
    let mut found = Vec::new();
    for line in lines.records() {
        let line = line.expect("a row");
        if line[9].is_empty() {
            continue;
        }
        let record = look(&kit, &stolen, &line[3]).await;
        found.push(format!("{}: {}", &line[4], record["discount"]));
    }
    assert!(
        found.is_empty(),
        "{} ID numbers with one list and one request for each booking: {found:?}",
        found.len()
    );
}

/// Goodwill of every kind of amount before the missing card. The papers add up to the money that is there, nothing is
/// below zero, and no centavo more can be sent back afterwards.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_164_the_papers_and_the_money_agree(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 06:30:00");
    let kinds = [DiscountKind::Senior, DiscountKind::Athlete];
    let amounts = [
        "0.01", "0.02", "0.07", "1.00", "33.33", "71.42", "71.43", "71.44", "99.99", "114.28",
        "114.29", "142.86", "171.43", "214.27",
    ];
    let mut n = 0;
    for kind in kinds {
        for amount in amounts {
            // At 7 AM an hour costs 300: a senior pays 214.29 and an athlete 240.00.
            let court = n % 5 + 1;
            let hour = format!("2027-03-03 {:02}:00", 7 + n / 5);
            n += 1;
            // The clock runs through the day, and a session ends after a while without a request.
            let ben = kit.sign_in("Ben").await;
            let code = booked(&kit, "confirmed", "Ramon", court, &[&hour], Some(kind)).await;
            let back = |amount: &str| {
                json!({
                    "to_settle_id": null, "amount": amount, "method": "cash", "reference_number": null,
                    "refunded_on": "2027-03-03", "reason": "The lights were off for a while",
                })
            };
            let (status, r) = act(&kit, &ben, &code, "refund", back(amount)).await;
            assert_eq!(status, StatusCode::OK, "{kind:?} {amount}: {r}");
            kit.at(&format!("{hour}:30"));
            let ben = kit.sign_in("Ben").await;
            let (status, r) = act(&kit, &ben, &code, "no-card", json!({"method": "cash"})).await;
            assert_eq!(status, StatusCode::OK, "{kind:?} {amount}: {r}");
            let sums = "select
                (select sum(coalesce(p.amount_arrived, p.amount_due) - p.refunded_total) from payment p
                 where p.booking_id = b.id)::text,
                (select sum(case d.kind when 'credit_memo' then -d.total when 'invoice' then d.total end) from sales_document d
                 where d.booking_id = b.id)::text,
                (select min(least(d.listed, d.before_vat, d.discount, d.vat, d.total, d.vatable_sales,
                   d.vat_exempt_sales)) >= 0 and bool_and(d.before_vat - d.discount + d.vat = d.total)
                 from sales_document d where d.booking_id = b.id)
                from booking b where b.code = $1";
            let (money, papers, sound): (String, String, bool) = sqlx::query_as(sums)
                .bind(&code)
                .fetch_one(&kit.admin)
                .await
                .expect("sums");
            assert_eq!(money, papers, "{kind:?} {amount}");
            assert!(sound, "{kind:?} {amount}: {}", r["documents"]);
            let all: rules::Money = money.parse().expect("money");
            let too_much = (all + "0.01".parse::<rules::Money>().expect("money")).to_string();
            let (status, _) = act(&kit, &ben, &code, "refund", back(&too_much)).await;
            assert_ne!(
                status,
                StatusCode::OK,
                "{kind:?} {amount}: {too_much} went back"
            );
        }
    }
    println!("{n} cases");
    // Two people at two counters press at the same moment.
    kit.at("2027-03-03 18:50:00");
    let ben = kit.sign_in("Ben").await;
    let code = booked(
        &kit,
        "confirmed",
        "Leo",
        5,
        SEVEN,
        Some(DiscountKind::Senior),
    )
    .await;
    let both =
        join_all((0..4).map(|_| act(&kit, &ben, &code, "no-card", json!({"method": "cash"}))))
            .await;
    let done = both.iter().filter(|(status, _)| *status == StatusCode::OK);
    assert_eq!(done.count(), 1, "the difference is paid once");
}
