//! The nightly clean-up: on its last day everything is there, the night after it is gone.

use jiff::civil::date;
use rules::{Kept, keep_until};
use serde_json::json;
use sqlx::PgPool;

use super::{booked, texts};
use crate::activity::{self, By, Entry};
use crate::mail::{self, Letter};
use crate::people::settings::clean_up;
use crate::testkit::Kit;

/// The clean-up of this day, at 3 AM.
async fn night(kit: &Kit, day: &str) {
    kit.at(&format!("{day} 03:00"));
    clean_up(&kit.app).await.expect("clean-up");
}

async fn run(kit: &Kit, sql: &'static str) {
    sqlx::raw_sql(sql).execute(&kit.admin).await.expect("rows");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_57_an_unpaid_hold_stays_through_31_march(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-01 19:00");
    booked(&kit, "Ana", 2, "2027-03-03 19:00", "held").await;
    night(&kit, "2027-03-31").await;
    let state = "select state from booking";
    assert_eq!(texts(&kit, state).await, ["ran_out"]);
    night(&kit, "2027-04-01").await;
    assert_eq!(kit.count("select count(*) from booking").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_57_a_screenshot_stays_through_29_february(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-08-30 10:00");
    booked(&kit, "Ana", 2, "2027-08-31 19:00", "confirmed").await;
    let private = "select count(*) from booking b join payment p on p.booking_id = b.id
        join screenshot s on s.payment_id = p.id join email e on e.booking_id = b.id
        where b.email is not null and b.mobile is not null and b.link_secret is not null and e.to_address is not null";
    night(&kit, "2028-02-29").await;
    assert_eq!(kit.count(private).await, 1);
    night(&kit, "2028-03-01").await;
    let left = "select count(*) from screenshot union all select count(*) from email where to_address is not null
        union all select count(*) from booking where coalesce(email, email_key, mobile, mobile_key) is not null
          or link_secret is not null";
    let left: Vec<i64> = sqlx::query_scalar(left)
        .fetch_all(&kit.admin)
        .await
        .expect("counts");
    assert_eq!(left, [0, 0, 0]);
    // The fingerprints still catch reuse, and the name belongs to a sale.
    let marks =
        "select count(*) from payment where file_hash is not null and picture_print is not null
        and reference_key is not null";
    assert_eq!(kit.count(marks).await, 1);
    assert_eq!(texts(&kit, "select name from booking").await, ["Ana"]);
}

/// The database deletes tax records by its own calendar and refuses a day that has not come yet. So this invoice is
/// twelve years older than the one in the card, and the last lines check the card's own dates.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_57_an_invoice_stays_to_the_end_of_the_tenth_year(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2015-03-02 10:00");
    kit.permit(41).await;
    booked(&kit, "Ana", 2, "2015-03-03 19:00", "confirmed").await;
    crate::sales::make_files(&kit.app).await.expect("its file");
    let mut tx = kit.app.db.begin().await.expect("begin");
    let entry = Entry {
        by: By::System,
        action: "payment.approved",
        booking: None,
        old: None,
        new: Some(json!({"amount": "400.00"})),
        reason: None,
    };
    activity::write(&mut tx, kit.app.clock.now(), entry)
        .await
        .expect("entry");
    tx.commit().await.expect("commit");
    let records = "select count(*) from sales_document union all select count(*) from document_file
        union all select count(*) from payment
        union all select count(*) from booking
        union all select count(*) from activity_log where action = 'payment.approved'";
    for (day, rows) in [("2025-12-31", 1), ("2026-01-01", 0)] {
        night(&kit, day).await;
        let left: Vec<i64> = sqlx::query_scalar(records)
            .fetch_all(&kit.admin)
            .await
            .expect("counts");
        assert_eq!(left, [rows; 5], "{day}");
    }
    let broken = "select count(*) from activity_log_broken";
    assert_eq!(kit.count(broken).await, 0);

    let last = keep_until(Kept::TaxRecord, date(2027, 3, 2));
    assert_eq!(last, date(2037, 12, 31));
}

/// A year of a full venue is too much for one statement, so the database clears one month in each call.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_57_a_year_of_tax_records_goes_month_by_month(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2014-01-02 10:00");
    kit.permit(0).await;
    for day in ["2014-01-02", "2014-01-31", "2014-03-02", "2015-01-02"] {
        kit.at(&format!("{day} 10:00"));
        booked(&kit, "Ana", 2, &format!("{day} 19:00"), "confirmed").await;
    }
    // Two credit memos for an invoice of January: one from May, and one from a year that is still kept.
    run(
        &kit,
        "insert into sales_document (id, kind, number, booking_id, corrects, reason, issued_at, issued_on, buyer_name,
             listed, before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content)
           select gen_random_uuid(), 'credit_memo', n, booking_id, id, 'made up', day, day, buyer_name,
             listed, before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content
           from sales_document, (values (1, date '2014-05-05'), (2, '2015-02-02')) memo (n, day) where number = 1;
         insert into activity_log (id, chain, at, who, action) select 0, '', at, 'system', 'made up'
           from unnest(array['2014-01-02T10:00+08', '2014-01-31T23:59+08', '2014-02-01T00:00+08', '2014-12-31T23:59+08',
             '2015-01-01T00:00+08']::timestamptz[]) at;",
    )
    .await;
    let broken = "select count(*) from activity_log_broken";
    for expected in [(2, 2), (1, 1)] {
        let once = "select documents, log_entries from purge_tax_records('2025-01-01')";
        let once: (i64, i64) = sqlx::query_as(once)
            .fetch_one(&kit.app.db)
            .await
            .expect("a month");
        assert_eq!(once, expected);
        assert_eq!(kit.count(broken).await, 0);
    }
    // The rest goes in one night.
    night(&kit, "2025-01-01").await;
    let left = "select kind || ' ' || number from sales_document order by 1";
    assert_eq!(texts(&kit, left).await, ["credit_memo 2", "invoice 4"]);
    let log = "select to_char(at at time zone 'Asia/Manila', 'YYYY-MM-DD') || ' ' || action from activity_log order by id";
    assert_eq!(
        texts(&kit, log).await,
        ["2015-01-01 made up", "2025-01-01 clean_up.done"]
    );
    assert_eq!(kit.count(broken).await, 0);
}

/// Ten years count from the last thing that happened to the money. Older years than in the other tests, because the
/// database refuses a day that has not come yet.
#[sqlx::test(migrations = "../../migrations")]
async fn a_booking_with_money_goes_ten_years_after_the_last_thing(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2013-03-02 10:00");
    for court in 1..=5 {
        booked(&kit, "Ana", court, "2013-03-03 19:00", "rejected").await;
    }
    booked(&kit, "Ana", 1, "2013-03-03 20:00", "rejected").await;
    run(
        &kit,
        "update booking set paper_number = case when starts_at = '2013-03-03T20:00:00+08' then 'paper'
           else (array['nothing', 'refund', 'decision', 'settled', 'open'])[court_id] end;
         update booking set paper_date = '2014-01-02' where paper_number = 'paper';
         update payment set amount_arrived = 300;
         update payment p set decided_at = '2014-01-02T10:00:00+08'
           from booking b where b.id = p.booking_id and b.paper_number = 'decision';
         insert into refund (id, payment_id, amount, method, refunded_on, reason, made_at, made_by)
           select gen_random_uuid(), p.id, 300, 'cash', '2014-01-02', 'Too little arrived', '2014-01-02T10:00:00+08', 1
           from payment p join booking b on b.id = p.booking_id where b.paper_number = 'refund';
         insert into to_settle (id, booking_id, payment_id, why, amount, created_at, closed_at, closed_how)
           select gen_random_uuid(), b.id, p.id, 'wrong_amount', 300, p.sent_at,
             case b.paper_number when 'settled' then '2014-01-02T10:00:00+08'::timestamptz end,
             case b.paper_number when 'settled' then 'refund' end
           from payment p join booking b on b.id = p.booking_id where b.paper_number in ('settled', 'open');",
    )
    .await;
    let left = "select paper_number from booking order by 1";
    night(&kit, "2023-12-31").await;
    assert_eq!(texts(&kit, left).await.len(), 6);
    night(&kit, "2024-01-01").await;
    let later = ["decision", "open", "paper", "refund", "settled"];
    assert_eq!(texts(&kit, left).await, later);
    night(&kit, "2025-01-01").await;
    assert_eq!(texts(&kit, left).await, ["open"]);
}

/// Every other row of "How long things are kept" in one night, 15 December: what belongs to Ana or Mia is on its last
/// day, what belongs to Leo or Ben is one day past it.
#[sqlx::test(migrations = "../../migrations")]
async fn data_retention_purge_takes_what_is_past_and_nothing_else(db: PgPool) {
    let kit = Kit::venue(db).await;
    for (name, half_year, month, clerk, to) in [
        ("Ana", "2027-06-15", "2027-11-15", 2, "mia@example.com"),
        ("Leo", "2027-06-14", "2027-11-14", 1, "ben@example.com"),
    ] {
        kit.at(&format!("{half_year} 10:00"));
        let list = Letter {
            kind: "todays_bookings",
            to,
            staff: Some(clerk),
            ..Letter::default()
        };
        let mut db = kit.app.db.acquire().await.expect("connection");
        mail::queue(&mut db, kit.app.clock.now(), list)
            .await
            .expect("queued");
        booked(&kit, name, 1, &format!("{half_year} 19:00"), "confirmed").await;
        booked(&kit, name, 2, &format!("{half_year} 20:00"), "rejected").await;
        kit.at(&format!("{month} 10:00"));
        booked(&kit, name, 3, &format!("{month} 21:00"), "held").await;
    }
    run(
        &kit,
        "update staff set password_hash = 'made-up', totp_secret = '\\x01' where name in ('Ben', 'Mia');
         update staff set switched_off_at = '2027-06-14T10:00:00+08' where name = 'Ben';
         update staff set switched_off_at = '2027-06-15T10:00:00+08' where name = 'Mia';
         insert into backup_code (staff_id, code_hash) select id, '\\x01' from staff where name in ('Ben', 'Mia');
         insert into staff_link (token_hash, staff_id, purpose, made_at, ends_at, used_at)
           select v.token, p.id, 'reset', '2027-12-15T02:30:00+08', v.ends_at, v.used_at from staff p, (values
             ('\\x01'::bytea, '2027-12-15T03:30:00+08'::timestamptz, null::timestamptz),
             ('\\x02', '2027-12-15T03:30:00+08', '2027-12-15T02:40:00+08'),
             ('\\x03', '2027-12-15T03:00:00+08', null)) v (token, ends_at, used_at) where p.name = 'Carla';
         insert into session (staff_id, token_hash, signed_in_at, last_used_at)
           select id, '\\x01', '2027-11-15T10:00:00+08', '2027-11-15T10:00:00+08' from staff where name = 'Carla';
         insert into mail_report (id, at) values
           ('kept', '2027-11-15T10:00:00+08'), ('gone', '2027-11-14T10:00:00+08');
         insert into request (key, what, created_at) values
           ('00000000-0000-7000-8000-00000000000a', '\\x00', '2027-12-14T03:00:00+08'),
           ('00000000-0000-7000-8000-00000000000b', '\\x00', '2027-12-14T02:59:59+08');
         insert into job_run (name, period, started_at) values
           ('morning_list', 'kept', '2027-06-15T06:00:00+08'), ('morning_list', 'gone', '2027-06-14T06:00:00+08');",
    )
    .await;
    night(&kit, "2027-12-15").await;

    for (what, sql, kept) in [
        (
            "contact details",
            "select name from booking where email is not null and mobile is not null and link_secret is not null
             order by state",
            &["Ana", "Ana", "Ana"][..],
        ),
        (
            "screenshots",
            "select b.name from screenshot s join payment p on p.id = s.payment_id join booking b on b.id = p.booking_id",
            &["Ana", "Ana"],
        ),
        (
            "names on rejected payments",
            "select name from booking where state = 'rejected' order by name",
            &["Ana", "Name deleted"],
        ),
        (
            "names on sales",
            "select name from booking where state = 'confirmed' order by name",
            &["Ana", "Leo"],
        ),
        (
            "unpaid holds",
            "select name from booking where state = 'ran_out'",
            &["Ana"],
        ),
        (
            "emails and passwords of staff",
            "select name from staff where email is not null and password_hash is not null
             or name = 'Carla' and email is not null order by name",
            &["Carla", "Mia"],
        ),
        (
            "names of staff",
            "select name from staff order by name",
            &["Ben", "Carla", "Mia"],
        ),
        (
            "backup codes",
            "select p.name from backup_code c join staff p on p.id = c.staff_id",
            &["Mia"],
        ),
        (
            "emails to staff",
            "select p.name from email e join staff p on p.id = e.staff_id",
            &["Mia"],
        ),
        (
            "links for staff",
            "select encode(token_hash, 'hex') from staff_link",
            &["01"],
        ),
        (
            "sessions",
            "select p.name from session s join staff p on p.id = s.staff_id",
            &["Carla"],
        ),
        ("mail reports", "select id from mail_report", &["kept"]),
        (
            "saved answers",
            "select right(key::text, 1) from request",
            &["a"],
        ),
        (
            "job runs",
            "select period from job_run where name = 'morning_list'",
            &["kept"],
        ),
    ] {
        assert_eq!(texts(&kit, sql).await, kept, "{what}");
    }
    let marks =
        "select count(*) from payment where file_hash is not null and reference_key is not null";
    assert_eq!(kit.count(marks).await, 4);

    // Counts in the log, and nothing about anybody.
    let log = "select new_value::text from activity_log where action = 'clean_up.done'";
    let counts: Vec<serde_json::Value> = texts(&kit, log)
        .await
        .iter()
        .map(|row| serde_json::from_str(row).expect("JSON"))
        .collect();
    assert_eq!(
        counts,
        [
            json!({"unpaid_holds": 1, "contact_details": 2, "names_on_rejected_payments": 1, "staff_accounts": 1,
            "emails_to_staff": 1})
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_61_the_clean_up_runs_once_a_night_and_catches_up(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-01 19:00");
    booked(&kit, "Ana", 2, "2027-03-03 19:00", "held").await;
    // The app was down for weeks and comes back in the middle of a day.
    kit.at("2027-04-05 14:00");
    clean_up(&kit.app).await.expect("clean-up");
    assert_eq!(kit.count("select count(*) from booking").await, 0);

    let report = "insert into mail_report (id, at) values ('old', '2027-01-01T00:00:00Z');
        insert into request (key, what, created_at)
          values ('00000000-0000-7000-8000-00000000000a', '\\x00', '2027-04-04T14:00:30+08')";
    let reports = "select count(*) from mail_report";
    run(&kit, report).await;
    for moment in ["2027-04-05 14:01", "2027-04-06 02:59"] {
        kit.at(moment);
        clean_up(&kit.app).await.expect("clean-up");
        assert_eq!(kit.count(reports).await, 1, "{moment}");
        // A saved answer does not wait for the night.
        let answers = "select count(*) from request";
        assert_eq!(kit.count(answers).await, 0, "{moment}");
    }
    night(&kit, "2027-04-06").await;
    assert_eq!(kit.count(reports).await, 0);
    assert_eq!(kit.count("select count(*) from job_run").await, 2);
    // A night in which nobody's data went leaves no entry.
    assert_eq!(kit.count("select count(*) from activity_log").await, 1);
}
