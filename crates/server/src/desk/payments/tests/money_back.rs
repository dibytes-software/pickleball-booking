//! Reversed approvals and refunds: GV-12, GV-38, GV-44, GV-50 and what belongs to them.

use axum::http::{Method, StatusCode};
use futures_util::future::join;
use rules::DiscountKind;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Proof, Waiting, approve, close_court, emails, entry, pay_difference, proof, record, reject,
    state, to_settle,
};
use crate::testkit::{As, Kit, manila};

/// What a clerk types after sending money by GCash.
pub(super) fn by_gcash(amount: &str) -> Value {
    json!({
        "to_settle_id": null, "amount": amount, "method": "gcash", "reference_number": "8800 1234",
        "refunded_on": "2027-03-01", "reason": "The court was closed",
    })
}

pub(super) async fn refund(kit: &Kit, who: &As, w: &Waiting, body: Value) -> (StatusCode, Value) {
    let path = format!("/api/staff/bookings/{}/refund", w.code);
    kit.post(&path, who, body).await
}

async fn reverse(kit: &Kit, who: &As, w: &Waiting) -> (StatusCode, Value) {
    let path = format!("/api/staff/bookings/{}/reverse", w.code);
    kit.post(&path, who, json!({"reason": "wrong payment"}))
        .await
}

/// The code in the QR picture of the player's email.
async fn door_code(kit: &Kit, w: &Waiting) -> String {
    sqlx::query_scalar!(
        "select token from door_code where booking_id = $1 and replaced_at is null",
        w.booking
    )
    .fetch_one(&kit.admin)
    .await
    .expect("a code")
}

/// What the check-in screen answers to this code.
async fn scan(kit: &Kit, who: &As, code: &str) -> Value {
    let (status, door) = kit
        .post("/api/staff/check-in", who, json!({"code": code}))
        .await;
    assert_eq!(status, StatusCode::OK, "{door}");
    door["answer"].clone()
}

/// The credit memos so far as (listed before VAT, VAT, total), each citing its invoice.
async fn credit_memos(kit: &Kit) -> Vec<(String, String, String)> {
    let rows = sqlx::query!(
        "select m.before_vat, m.vat, m.total from sales_document m join sales_document i on i.id = m.corrects
         where m.kind = 'credit_memo' and i.kind = 'invoice' order by m.number"
    )
    .fetch_all(&kit.admin)
    .await
    .expect("memos");
    let text = |amount: rules::Money| format!("{amount:.2}");
    rows.into_iter()
        .map(|m| (text(m.before_vat), text(m.vat), text(m.total)))
        .collect()
}

fn memo(before_vat: &str, vat: &str, total: &str) -> (String, String, String) {
    (before_vat.into(), vat.into(), total.into())
}

/// Leo's paid booking on Court 1, whose court was closed.
async fn leo_without_court(kit: &Kit, ben: &As) -> Waiting {
    let sent = Proof {
        name: "Leo",
        court: 1,
        sent_at: "2027-03-01 08:00",
        number: "5555 5555",
        ..Default::default()
    };
    let leo = proof(kit, sent).await;
    let (status, answer) = approve(kit, ben, &leo, "400.00").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    close_court(kit, ben, &leo, &["2027-03-03 19:00"]).await;
    leo
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_12_part_of_a_booking_is_lost(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let evening = ["2027-03-03 19:00", "2027-03-03 20:00"];
    let cases = [
        (
            "Ana",
            None,
            "800.00",
            "400.00",
            memo("357.15", "42.85", "400.00"),
        ),
        (
            "Ramon",
            Some(DiscountKind::Senior),
            "571.43",
            "285.72",
            // No VAT: 357.15 before the discount of 71.43.
            memo("357.15", "0.00", "285.72"),
        ),
    ];
    for (court, (name, kind, paid, back, expected)) in (1..).zip(cases) {
        let sent = Proof {
            name,
            court,
            hours: &evening,
            sent_at: "2027-03-01 08:00",
            number: &format!("6000 000{court}"),
            kind,
            ..Default::default()
        };
        let w = proof(&kit, sent).await;
        assert_eq!(approve(&kit, &ben, &w, paid).await.0, StatusCode::OK);
        close_court(&kit, &ben, &w, &evening[1..]).await;
        let list = to_settle(&kit, &ben).await;
        assert_eq!(list, [entry(&w, "closed_court", back)]);
        let (status, answer) = refund(&kit, &ben, &w, by_gcash(back)).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(credit_memos(&kit).await.pop(), Some(expected));
        assert_eq!(state(&kit, &w).await, "confirmed", "one hour is left");
        assert!(to_settle(&kit, &ben).await.is_empty());
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_44_full_refund(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let leo = leo_without_court(&kit, &ben).await;
    let (status, answer) = refund(&kit, &ben, &leo, by_gcash("400.01")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::BAD_REQUEST, &json!("too_much"))
    );
    let (status, answer) = refund(&kit, &ben, &leo, by_gcash("400.00")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["state"], "refunded");
    assert_eq!(
        credit_memos(&kit).await,
        [memo("357.14", "42.86", "400.00")]
    );
    let (status, answer) = refund(&kit, &ben, &leo, by_gcash("0.01")).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::BAD_REQUEST, &json!("too_much"))
    );
    let sent_back =
        "select count(*) from refund where amount = 400.00 and reference_number = '8800 1234'";
    assert_eq!(kit.count(sent_back).await, 1);
    assert_eq!(kit.count("select count(*) from refund").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_50_settled_by_a_refund(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let leo = leo_without_court(&kit, &ben).await;
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&leo, "closed_court", "400.00")]);
    let (_, open) = kit.get("/api/staff/to-settle", &ben).await;
    let mut body = by_gcash("400.00");
    body["to_settle_id"] = open["rows"][0]["id"].clone();
    let key = Uuid::now_v7();
    let path = format!("/api/staff/bookings/{}/refund", leo.code);
    let send = || kit.send(Method::POST, &path, &ben, key, body.clone());
    let (one, two) = join(send(), send()).await;
    assert_eq!(one, two, "the same form twice has one effect");
    assert_eq!(one.0, StatusCode::OK, "{}", one.1);
    assert!(to_settle(&kit, &ben).await.is_empty());
    let closed = &one.1["to_settle"][0]["closed"];
    assert_eq!(
        (&closed["how"], &closed["by"]),
        (&json!("refund"), &json!("Ben"))
    );
    // Sold before the permit: there is no invoice, so there is no credit memo.
    assert!(credit_memos(&kit).await.is_empty());
    assert_eq!(
        emails(&kit, &leo).await,
        ["yours", "closed_court", "money_back"]
    );
    let told = "select count(*) from email where kind = 'money_back' and data->>'amount' = '400.00'
                and data->>'reference_number' = '8800 1234'";
    assert_eq!(kit.count(told).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_38_reverse_an_approval(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-03 18:30:00");
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let ana = proof(&kit, Proof::default()).await;
    approve(&kit, &ben, &ana, "500.00").await;
    let first = door_code(&kit, &ana).await;
    let (status, answer) = reverse(&kit, &ben, &ana).await;
    assert_eq!(
        (status, &answer["code"]),
        (StatusCode::FORBIDDEN, &json!("not_allowed"))
    );
    assert_eq!(state(&kit, &ana).await, "confirmed");

    let (status, answer) = reverse(&kit, &carla, &ana).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["booking"]["state"], "to_check");
    assert_eq!(scan(&kit, &ben, &first).await, "not_approved");
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);
    assert_eq!(
        credit_memos(&kit).await,
        [memo("357.14", "42.86", "400.00")]
    );
    // The extra 100.00 are part of what is checked again.
    assert!(to_settle(&kit, &ben).await.is_empty());
    assert_eq!(record(&kit, &ben, &ana).await["decision"], Value::Null);
    assert_eq!(emails(&kit, &ana).await, ["yours", "checking"]);
    let log = "select count(*) from activity_log where (action, who) in
               (('payment.approved', 'Ben'), ('payment.reversed', 'Carla'))";
    assert_eq!(kit.count(log).await, 2);
    let reason = "select count(*) from activity_log where reason = 'wrong payment'";
    assert_eq!(kit.count(reason).await, 1);

    // Approved again: a new code for the door, a new invoice with its own number.
    assert_eq!(approve(&kit, &ben, &ana, "400.00").await.0, StatusCode::OK);
    assert_eq!(scan(&kit, &ben, &first).await, "replaced");
    let second = door_code(&kit, &ana).await;
    assert_eq!(scan(&kit, &ben, &second).await, "in");
    let invoices =
        "select count(*) from sales_document where kind = 'invoice' and number in (42, 43)";
    assert_eq!(kit.count(invoices).await, 2);
}

/// Entered by mistake at the counter, without an email address.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_38_a_walk_in_goes_the_same_way(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:30:00");
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let form = json!({
        "court_id": 2, "hours": [manila("2027-03-03 19:00")], "name": "Leo", "email": null, "mobile": null,
        "method": "cash", "reference_number": null, "discount": null, "company": null, "paper": null,
    });
    let (status, sold) = kit.post("/api/staff/walk-ins", &ben, form).await;
    assert_eq!(status, StatusCode::OK, "{sold}");
    let walk_in = sqlx::query_as!(
        Waiting,
        "select b.id as booking, p.id as payment, b.code from booking b join payment p on p.booking_id = b.id"
    )
    .fetch_one(&kit.admin)
    .await
    .expect("the walk-in");
    let missing = "select count(*) from booking where paper_needed and paper_number is null";
    assert_eq!(kit.count(missing).await, 1);
    let (status, answer) = reverse(&kit, &carla, &walk_in).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(kit.count(missing).await, 0, "nothing is sold now");
    assert_eq!(kit.count("select count(*) from court_hour").await, 1);
    let (_, desk) = kit.get("/api/staff/desk", &ben).await;
    assert_eq!(
        desk["to_check"][0]["code"],
        json!(walk_in.code),
        "it stands in the queue"
    );
    assert_eq!(
        reject(&kit, &ben, &walk_in, "no_money", "0.00").await.0,
        StatusCode::OK
    );
    assert_eq!(kit.count("select count(*) from court_hour").await, 0);
}

/// What the diagram of a booking has no arrow for.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_31_only_a_standing_approval_can_be_reversed(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
    let sent = Proof {
        sent_at: "2027-03-01 08:00",
        ..Default::default()
    };
    let ana = proof(&kit, sent).await;
    let refused = async |w: &Waiting| {
        let (status, answer) = reverse(&kit, &carla, w).await;
        assert_eq!(
            (status, &answer["code"]),
            (StatusCode::CONFLICT, &json!("not_possible"))
        );
    };
    refused(&ana).await;
    approve(&kit, &ben, &ana, "500.00").await;
    // Checked in: the approval can still have been wrong. That she came stays noted.
    sqlx::query!("update booking set checked_in_at = made_at, checked_in_by = 1")
        .execute(&kit.admin)
        .await
        .expect("checked in");
    let (status, answer) = reverse(&kit, &carla, &ana).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(answer["booking"]["checked_in_at"].is_string());
    let path = format!("/api/staff/bookings/{}/reverse", ana.code);
    let (_, answer) = kit.post(&path, &carla, json!({"reason": "x"})).await;
    assert!(answer["fields"]["reason"].is_string());

    // Part of the money went back: there is no whole payment left to check.
    approve(&kit, &ben, &ana, "500.00").await;
    refund(&kit, &ben, &ana, by_gcash("100.00")).await;
    refused(&ana).await;
    refused(&leo_without_court(&kit, &ben).await).await;
    let (status, _) = kit
        .post(
            "/api/staff/bookings/XXX-XXX/reverse",
            &carla,
            json!({"reason": "wrong payment"}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_33_what_a_refund_needs(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let leo = leo_without_court(&kit, &ben).await;
    for (field, wrong) in [
        ("amount", json!("0.00")),
        ("reference_number", json!(null)),
        ("reason", json!("no")),
        ("refunded_on", json!("2027-03-02")),
        ("refunded_on", json!("2027-02-28")),
    ] {
        let mut body = by_gcash("400.00");
        body[field] = wrong;
        let (status, answer) = refund(&kit, &ben, &leo, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{field}");
        assert!(answer["fields"][field].is_string(), "{field}: {answer}");
    }
    assert_eq!(kit.count("select count(*) from refund").await, 0);

    // Less than the entry: the rest stays on the list. Cash needs no reference number.
    let mut body = by_gcash("300.00");
    body["method"] = json!("cash");
    body["reference_number"] = json!(null);
    let (status, answer) = refund(&kit, &ben, &leo, body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let list = to_settle(&kit, &ben).await;
    assert_eq!(list, [entry(&leo, "closed_court", "100.00")]);
    assert_eq!(state(&kit, &leo).await, "no_court");
    refund(&kit, &ben, &leo, by_gcash("100.00")).await;
    assert_eq!(state(&kit, &leo).await, "refunded");
    let memos = "select sum(total)::bigint from sales_document where kind = 'credit_memo'";
    assert_eq!(kit.count(memos).await, 400);
}

/// Extra money was never invoiced, so sending it back changes no invoice.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_33_extra_money_goes_back_without_a_credit_memo(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let ben = kit.sign_in("Ben").await;
    let sent = Proof {
        sent_at: "2027-03-01 08:00",
        ..Default::default()
    };
    let ana = proof(&kit, sent).await;
    let (_, answer) = refund(&kit, &ben, &ana, by_gcash("100.00")).await;
    assert_eq!(
        answer["code"], "not_possible",
        "nobody has checked the payment yet"
    );
    approve(&kit, &ben, &ana, "500.00").await;
    let (status, answer) = refund(&kit, &ben, &ana, by_gcash("100.00")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(state(&kit, &ana).await, "confirmed");
    assert!(credit_memos(&kit).await.is_empty());
    // The whole price goes back although she still has the court: that does lower the sale.
    let (status, answer) = refund(&kit, &ben, &ana, by_gcash("400.00")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        credit_memos(&kit).await,
        [memo("357.14", "42.86", "400.00")]
    );
}

/// A senior without a card paid the difference at the door, so the closed court puts two payments on the list. Each
/// goes back on its own, and the last one ends the booking.
#[sqlx::test(migrations = "../../migrations")]
async fn a_difference_paid_at_the_door_goes_back_too(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    let sent = Proof {
        name: "Ramon",
        sent_at: "2027-03-01 08:00",
        kind: Some(DiscountKind::Senior),
        ..Default::default()
    };
    let ramon = proof(&kit, sent).await;
    approve(&kit, &ben, &ramon, "285.71").await;
    pay_difference(&kit, &ramon).await;
    close_court(&kit, &ben, &ramon, &["2027-03-03 19:00"]).await;
    let mut list = to_settle(&kit, &ben).await;
    list.sort();
    let both = [
        entry(&ramon, "closed_court", "114.29"),
        entry(&ramon, "closed_court", "285.71"),
    ];
    assert_eq!(list, both);
    for (back, then) in [("114.29", "no_court"), ("285.71", "refunded")] {
        let (status, answer) = refund(&kit, &ben, &ramon, by_gcash(back)).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(state(&kit, &ramon).await, then);
    }
    let both = "select count(*) from payment where refunded_total = amount_arrived";
    assert_eq!(kit.count(both).await, 2);
}

/// Two clerks write down the same refund in the same moment, many rounds. Exactly one fits.
#[sqlx::test(migrations = "../../migrations")]
async fn data_no_lost_update_of_two_refunds_at_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let (ben, mia) = (kit.sign_in("Ben").await, kit.sign_in("Mia").await);
    for round in 0..15 {
        let hours = [&*format!("2027-03-03 {:02}:00", 7 + round)];
        let sent = Proof {
            hours: &hours,
            sent_at: "2027-03-01 08:00",
            number: &format!("7100 {round:04}"),
            ..Default::default()
        };
        let w = proof(&kit, sent).await;
        let due = record(&kit, &ben, &w).await["amount_due"].clone();
        let due = due.as_str().expect("amount");
        approve(&kit, &ben, &w, due).await;
        close_court(&kit, &ben, &w, &hours).await;
        let one = refund(&kit, &ben, &w, by_gcash(due));
        let two = refund(&kit, &mia, &w, by_gcash(due));
        let (one, two) = join(one, two).await;
        let mut both = [one.0, two.0];
        both.sort();
        assert_eq!(
            both,
            [StatusCode::OK, StatusCode::BAD_REQUEST],
            "round {round}"
        );
    }
    assert_eq!(kit.count("select count(*) from refund").await, 15);
    let memos = "select count(*) from sales_document where kind = 'credit_memo'";
    assert_eq!(kit.count(memos).await, 15);
    let whole = "select count(*) from payment where refunded_total = amount_due";
    assert_eq!(kit.count(whole).await, 15);
}
