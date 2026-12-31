use std::collections::BTreeMap;

use axum::http::StatusCode;
use rules::Amounts;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::*;
use crate::mail::testing::Fake;
use crate::public::tests::{link, proofs::prove};
use crate::sales::credit_memo;
use crate::sales::tests::{
    Sale as Sold, ana, approve, code_of, get_file, money, paper, refund, words_of,
};
use crate::testkit::{As, Kit};

/// A row of a file, each cell under the name of its column.
type Line = BTreeMap<String, String>;

fn read(file: &[u8]) -> Vec<Line> {
    let rows = file.strip_prefix(UTF8).expect("a mark for Excel");
    let mut rows = csv::Reader::from_reader(rows);
    rows.deserialize().collect::<Result<_, _>>().expect("rows")
}

async fn download_as_carla(kit: &Kit, list: &str, from: &str, to: &str) -> Vec<u8> {
    let carla = kit.sign_in("Carla").await;
    let path = format!("/api/staff/downloads/{list}.csv?from={from}&to={to}");
    let (status, file) = get_file(kit, &path, &carla).await;
    assert_eq!(status, StatusCode::OK, "{path}");
    file
}

async fn rows_of(kit: &Kit, list: &str, from: &str, to: &str) -> Vec<Line> {
    read(&download_as_carla(kit, list, from, to).await)
}

fn sum(rows: &[Line], column: &str) -> String {
    let amounts = rows.iter().map(|row| row[column].as_str());
    let sum: Money = amounts.filter(|a| !a.is_empty()).map(money).sum();
    rules::two_places(sum).to_string()
}

fn cells<'a>(row: &'a Line, columns: &[&str]) -> Vec<&'a str> {
    columns.iter().map(|c| row[*c].as_str()).collect()
}

async fn lower(kit: &Kit, booking: Uuid, back: &Amounts) {
    let mut tx = kit.app.db.begin().await.expect("begin");
    let now = kit.app.clock.now();
    let memo = credit_memo(&mut tx, now, booking, back, "Rain closed the court").await;
    memo.expect("credit memo").expect("an invoice");
    tx.commit().await.expect("commit");
}

async fn note_paper_number(kit: &Kit, booking: Uuid, number: &str) {
    let sql = "update booking set paper_number = $2, paper_date = '2027-03-01' where id = $1";
    let noted = sqlx::query(sql).bind(booking).bind(number);
    noted.execute(&kit.admin).await.expect("number");
}

/// Ramon has no card at the door and pays the difference in cash.
async fn no_card(kit: &Kit, booking: Uuid) {
    let ben = kit.sign_in("Ben").await;
    let path = format!(
        "/api/staff/bookings/{}/no-card",
        code_of(kit, booking).await
    );
    good(kit.post(&path, &ben, json!({"method": "cash"})).await);
}

/// The answer to a request that has to work.
fn good((status, answer): (StatusCode, Value)) -> Value {
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// What the closing totals of 2 March say came in by GCash.
async fn gcash(kit: &Kit, who: &As) -> Value {
    let day = good(kit.get("/api/staff/money/2027-03-02", who).await);
    assert_eq!(day["methods"][1]["method"], "gcash");
    day["methods"][1]["came_in"].clone()
}

/// The jobs that make the PDFs and send what is due.
async fn send_emails(kit: &Kit) {
    crate::sales::make_files(&kit.app).await.expect("files");
    crate::mail::send_due(&kit.app).await.expect("emails");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_41_a_month_adds_up_to_the_centavo(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-02-28 12:00:00");
    kit.permit(41).await;
    ana().of("Leo", 1).sold(&kit).await;
    kit.at("2027-03-01 09:00:00");
    let two_hours = Sold {
        hours: vec!["2027-03-03 20:00", "2027-03-03 21:00"],
        company: Some((
            "Ace Trading Corp.",
            "88 Sample Avenue, \"Unit 5\"",
            "987654321001",
        )),
        ..ana()
    };
    let two_hours = two_hours.sold(&kit).await.0;
    let senior = Sold {
        discount: Some(("senior", "OSCA-12345")),
        ..ana().of("Ramon", 3)
    };
    let senior = senior.sold(&kit).await.0;
    let athlete = Sold {
        discount: Some(("athlete", "PSC-0099")),
        ..ana().of("Leo", 4)
    };
    athlete.sold(&kit).await;
    kit.at("2027-03-15 10:00:00");
    let paid = rules::amounts(money("800"), None);
    lower(
        &kit,
        two_hours,
        &rules::part_lost(&paid, money("400"), None),
    )
    .await;
    lower(
        &kit,
        senior,
        &rules::amounts(money("400"), "senior".parse().ok()),
    )
    .await;
    kit.at("2027-03-31 23:59:59");
    ana().sold(&kit).await;
    kit.at("2027-04-01 00:00:00");
    ana().of("Mia", 5).sold(&kit).await;

    let march = rows_of(&kit, "sales", "2027-03-01", "2027-03-31").await;
    assert_eq!(march.len(), 6);
    assert_eq!(sum(&march, "Total"), "1120.00");
    let in_the_books =
        "select (sum(case kind when 'invoice' then total else -total end) * 100)::bigint
        from sales_document where issued_on between '2027-03-01' and '2027-03-31'";
    assert_eq!(kit.count(in_the_books).await, 112_000);
    let net = money(&sum(&march, "Sales with VAT")) + money(&sum(&march, "Sales free of VAT"));
    assert_eq!(net, money(&sum(&march, "Net sales")));
    assert_eq!(net + money(&sum(&march, "VAT")), money("1120.00"));

    // Everything R-43 asks for.
    let columns = [
        "Date",
        "TIN",
        "Customer",
        "Address",
        "Description",
        "Number",
        "Total",
        "Discount",
        "VAT",
        "Net sales",
    ];
    let expected = [
        "2027-03-01",
        "987-654-321-001",
        "Ace Trading Corp.",
        "88 Sample Avenue, \"Unit 5\"",
        "Court 2, Wed 3 March 2027, 8 to 10 PM",
        "000043",
        "800.00",
        "0.00",
        "85.71",
        "714.29",
    ];
    assert_eq!(cells(&march[0], &columns), expected);
    let memo = cells(
        &march[3],
        &["Date", "Document", "Number", "Corrects invoice", "Total"],
    );
    assert_eq!(
        memo,
        ["2027-03-15", "Credit memo", "000001", "000043", "-400.00"]
    );

    let discounts = rows_of(&kit, "discounts", "2027-03-01", "2027-03-31").await;
    let short: Vec<_> = discounts
        .iter()
        .map(|row| {
            cells(
                row,
                &[
                    "Name",
                    "ID number",
                    "Price with VAT",
                    "Discount",
                    "Date",
                    "Number",
                ],
            )
        })
        .collect();
    let expected = [
        [
            "Ramon",
            "OSCA-12345",
            "400.00",
            "71.43",
            "2027-03-01",
            "000044",
        ],
        ["Leo", "PSC-0099", "400.00", "71.43", "2027-03-01", "000045"],
        [
            "Ramon",
            "OSCA-12345",
            "-400.00",
            "-71.43",
            "2027-03-15",
            "000002",
        ],
    ];
    assert_eq!(short, expected);
    assert_eq!(discounts[0]["Legal discount"], "Senior citizen");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_55_ana_from_phone_to_court(db: PgPool) {
    let mut kit = Kit::venue(db).await;
    let mail = Fake::start(&mut kit).await;
    kit.at("2027-03-02 17:00:00");
    kit.permit(41).await;
    let hold = kit.ana(&["2027-03-03 19:00"]);
    let ana = link(&good(kit.post("/api/bookings", &As::Player, hold).await));
    kit.at("2027-03-02 17:06:00");
    let proven = good(prove(&kit, &ana).await);
    let code = proven["code"].as_str().expect("a code");
    send_emails(&kit).await;

    kit.at("2027-03-02 17:12:00");
    let ben = kit.sign_in("Ben").await;
    assert_eq!(gcash(&kit, &ben).await, "0.00");
    let desk = good(kit.get("/api/staff/desk", &ben).await);
    let line = &desk["to_check"][0];
    // The page counts the 6 minutes from these two.
    assert_eq!(line["sent_at"], "2027-03-02T09:06:00Z");
    assert_eq!(desk["now"], "2027-03-02T09:12:00Z");
    let payment = line["id"].as_str().expect("a payment");
    let approve = format!("/api/staff/payments/{payment}/approve");
    good(
        kit.post(&approve, &ben, json!({"amount_arrived": "400.00"}))
            .await,
    );
    send_emails(&kit).await;

    kit.at("2027-03-03 18:52:00");
    let ben = kit.sign_in("Ben").await;
    let door = good(
        kit.post("/api/staff/check-in", &ben, json!({"code": code}))
            .await,
    );
    assert_eq!(door["answer"], "in");
    assert_eq!(door["booking"]["checked_in_at"], "2027-03-03T10:52:00Z");
    send_emails(&kit).await;

    let sent = mail.sent();
    let subjects: Vec<_> = sent.iter().map(|m| &m.body["subject"]).collect();
    assert_eq!(
        subjects,
        ["We are checking your payment", "Court 2 is yours"]
    );
    assert_eq!(kit.count("select count(*) from email").await, 2);

    let record = good(kit.get(&format!("/api/staff/bookings/{code}"), &ben).await);
    assert_eq!(record["documents"].as_array().map(Vec::len), Some(1));
    let invoice = record["documents"][0]["id"].as_str().expect("an invoice");
    let invoice = paper(&kit, invoice.parse().expect("an id")).await;
    assert_eq!(invoice.number.as_deref(), Some("000042"));
    assert_eq!(invoice.date, "2 March 2027");
    let amounts = [invoice.before_vat, invoice.vat, invoice.total];
    assert_eq!(amounts, ["357.14", "42.86", "400.00"].map(money));
    assert_eq!(gcash(&kit, &ben).await, "400.00");

    let sales = rows_of(&kit, "sales", "2027-03-02", "2027-03-03").await;
    assert_eq!(sales.len(), 1);
    let columns = [
        "Date",
        "Number",
        "Price before VAT",
        "VAT",
        "Total",
        "Booking code",
    ];
    let expected = ["2027-03-02", "000042", "357.14", "42.86", "400.00", code];
    assert_eq!(cells(&sales[0], &columns), expected);
    let mut log = rows_of(&kit, "log", "2027-03-02", "2027-03-03").await;
    log.retain(|entry| entry["What happened"].starts_with("Payment approved"));
    assert_eq!(log.len(), 1);
    let columns = ["Who", "At", "Booking code"];
    assert_eq!(
        cells(&log[0], &columns),
        ["Ben", "2027-03-02 17:12:00", code]
    );
}

/// What the tax archive of March says was paid, less what was sent back, is what its invoices say, less its credit
/// memos. Leo's sale was in February, before the permit, so his refund has no credit memo.
#[sqlx::test(migrations = "../../migrations")]
async fn gv_56_the_tax_archive_agrees_with_itself(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-02-27 10:00:00");
    let (leo, _) = ana().of("Leo", 1).sold(&kit).await;
    kit.at("2027-03-02 17:30:00");
    kit.permit(42).await;
    refund(&kit, leo, "400.00", "cash", "2027-03-02").await;
    let ramon = Sold {
        discount: Some(("senior", "OSCA-12345")),
        ..ana().of("Ramon", 3)
    };
    let (booking, _) = ramon.sold(&kit).await;
    kit.at("2027-03-03 18:50:00");
    no_card(&kit, booking).await;

    let archive = crate::copies::archive::lists("2027-03-01".parse().expect("a month"));
    let sum = async |table: &str, amount: &str| -> Money {
        let (_, rows) = archive
            .iter()
            .find(|(name, _)| *name == table)
            .expect("a list");
        let sql = format!("select sum({amount}) from ({rows}) r");
        let sum = sqlx::query_scalar(sqlx::AssertSqlSafe(sql));
        sum.fetch_one(&kit.admin).await.expect("a sum")
    };
    let paid = sum("payment", "amount_arrived").await;
    let back = sum("refund", "amount").await;
    let signed = "case kind when 'credit_memo' then -total else total end";
    let sold = sum("sales_document", signed).await;
    assert_eq!(
        (paid, back, sold),
        (money("800.00"), money("400.00"), money("400.00"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_56_both_lists_after_the_door(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-02 17:30:00");
    kit.permit(42).await;
    let ramon = Sold {
        discount: Some(("senior", "OSCA-12345")),
        ..ana().of("Ramon", 3)
    };
    let (booking, first) = ramon.sold(&kit).await;
    assert_eq!(first.number, Some(43));
    kit.at("2027-03-03 18:50:00");
    no_card(&kit, booking).await;
    let sales = rows_of(&kit, "sales", "2027-03-02", "2027-03-03").await;
    let short: Vec<_> = sales
        .iter()
        .map(|row| {
            cells(
                row,
                &["Document", "Number", "Sales free of VAT", "VAT", "Total"],
            )
        })
        .collect();
    let expected = [
        ["Invoice", "000043", "285.71", "0.00", "285.71"],
        ["Credit memo", "000001", "-285.71", "0.00", "-285.71"],
        ["Invoice", "000044", "0.00", "42.86", "400.00"],
    ];
    assert_eq!(short, expected);
    assert_eq!(sum(&sales, "Total"), "400.00");
    let discounts = rows_of(&kit, "discounts", "2027-03-02", "2027-03-03").await;
    assert_eq!(discounts.len(), 2);
    let columns = ["Name", "ID number", "Discount", "Number"];
    let expected = ["Ramon", "OSCA-12345", "71.43", "000043"];
    assert_eq!(cells(&discounts[0], &columns), expected);
    for column in ["Discount", "Total", "Price with VAT"] {
        assert_eq!(sum(&discounts, column), "0.00", "{column}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sale_with_an_invoice_on_paper_stands_in_the_list_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    let before = ana().of("Leo", 1).sold(&kit).await.0;
    ana().of("Mia", 2).sold(&kit).await;
    ana().of("Ben", 3).to_check(&kit).await;
    note_paper_number(&kit, before, "000124").await;
    let columns = ["Document", "Number", "Paper invoice date", "Total"];
    let sales = rows_of(&kit, "sales", "2027-03-01", "2027-03-01").await;
    let short: Vec<_> = sales.iter().map(|row| cells(row, &columns)).collect();
    let expected = [
        ["Paper invoice", "000124", "2027-03-01", "400.00"],
        ["Paper invoice", "", "", "400.00"],
    ];
    assert_eq!(short, expected);

    // Sold on paper during an outage, after the permit: the emailed invoice cites the paper one and counts alone.
    kit.permit(41).await;
    kit.at("2027-03-02 09:00:00");
    let outage = ana().of("Ana Cruz", 4).to_check(&kit).await;
    note_paper_number(&kit, outage, "000125").await;
    approve(&kit, outage).await;
    let sales = rows_of(&kit, "sales", "2027-03-02", "2027-03-02").await;
    assert_eq!(sales.len(), 1);
    let columns = [
        "Document",
        "Number",
        "Paper invoice number",
        "Paper invoice date",
    ];
    let expected = ["Invoice", "000042", "000125", "2027-03-01"];
    assert_eq!(cells(&sales[0], &columns), expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_50_a_name_that_looks_like_a_formula(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let names = [
        "=1+1",
        "+1",
        "-1",
        "@SUM(A1)",
        "\t=1+1",
        "Ana, \"Ace\" Peña",
    ];
    let mut booking = Uuid::nil();
    for (name, court) in names.into_iter().zip([1, 2, 3, 4, 5, 1]) {
        let hour = if name.starts_with("Ana") {
            "2027-03-03 18:00"
        } else {
            "2027-03-03 19:00"
        };
        let sale = Sold {
            hours: vec![hour],
            ..ana().of(name, court)
        };
        booking = sale.sold(&kit).await.0;
    }
    refund(&kit, booking, "100.00", "cash", "2027-03-01").await;
    let shown = [
        "'=1+1",
        "'+1",
        "'-1",
        "'@SUM(A1)",
        "'\t=1+1",
        "Ana, \"Ace\" Peña",
    ];
    for (list, day, column) in [
        ("sales", "2027-03-01", "Customer"),
        ("payments", "2027-03-01", "Name"),
        ("bookings", "2027-03-03", "Name"),
    ] {
        let rows = rows_of(&kit, list, day, day).await;
        for name in shown {
            assert!(
                rows.iter().any(|row| row[column] == name),
                "{name:?} in {list}"
            );
        }
        assert!(rows.iter().all(|row| shown.contains(&row[column].as_str())));
    }
    // Amounts stay numbers, also below zero, and add up to the net of the closing totals.
    let payments = rows_of(&kit, "payments", "2027-03-01", "2027-03-01").await;
    let back = payments.last().expect("a refund");
    let columns = ["What", "Method", "Amount", "By", "Reason"];
    let expected = ["Refund", "Cash", "-100.00", "Ben", "Rain closed the court"];
    assert_eq!(cells(back, &columns), expected);
    let ben = kit.sign_in("Ben").await;
    let (_, day) = kit.get("/api/staff/money/2027-03-01", &ben).await;
    assert_eq!(day["net"], sum(&payments, "Amount"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn bookings_and_payments_in_words(db: PgPool) {
    let kit = Kit::venue(db).await;
    let booking = ana().sold(&kit).await.0;
    ana().of("Leo", 3).to_check(&kit).await;
    let code = code_of(&kit, booking).await;
    let bookings = rows_of(&kit, "bookings", "2027-03-03", "2027-03-03").await;
    let columns = [
        "Day of play",
        "Hours",
        "Court",
        "Booking code",
        "State",
        "Booked through",
        "Made at",
        "Total",
    ];
    let expected = [
        "2027-03-03",
        "7 to 8 PM",
        "Court 2",
        &code,
        "Confirmed",
        "Online",
        "2027-03-01 09:00:00",
        "400.00",
    ];
    assert_eq!(cells(&bookings[0], &columns), expected);
    assert_eq!(bookings[1]["State"], "To check");
    let payments = rows_of(&kit, "payments", "2027-03-01", "2027-03-01").await;
    let columns = [
        "What",
        "Method",
        "Reference number",
        "Amount due",
        "Amount",
        "Decision",
        "By",
    ];
    let expected = [
        "Payment",
        "GCash",
        "1234 567 890123",
        "400.00",
        "400.00",
        "Approved",
        "Ben",
    ];
    assert_eq!(cells(&payments[0], &columns), expected);
    let not_checked = ["Payment", "GCash", "1234 567 890123", "400.00", "", "", ""];
    assert_eq!(cells(&payments[1], &columns), not_checked);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_long_list_arrives_whole_and_in_order(db: PgPool) {
    let kit = Kit::venue(db).await;
    sqlx::query(
        "insert into activity_log (at, who, action, reason)
         select '2027-02-28T16:00:00Z'::timestamptz + n * interval '6 minutes', 'Ben', 'test.done', repeat('x', 200)
         from generate_series(0, 1199) n",
    )
    .execute(&kit.admin)
    .await
    .expect("log");
    let log = rows_of(&kit, "log", "2027-03-01", "2027-03-05").await;
    let numbers: Vec<i32> = log.iter().map(|r| r["Entry"].parse().expect("n")).collect();
    assert_eq!(numbers, (1..=1200).collect::<Vec<_>>());
    let columns = ["At", "Who", "What happened"];
    assert_eq!(
        cells(&log[0], &columns),
        ["2027-03-01 00:00:00", "Ben", "Test done"]
    );
    // Five days of 240 entries each. The second one alone:
    let day = rows_of(&kit, "log", "2027-03-02", "2027-03-02").await;
    assert_eq!(
        (day.len(), day[0]["At"].as_str()),
        (240, "2027-03-02 00:00:00")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_owner_downloads_and_the_zip_gets_the_same_lists(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    ana().sold(&kit).await;
    let ben = kit.sign_in("Ben").await;
    let (from, to) = ("2027-03-01", "2027-03-03");
    for list in List::ALL {
        let name = list.name();
        let path = format!("/api/staff/downloads/{name}.csv?from={from}&to={to}");
        for (who, status) in [(&ben, 403), (&As::Player, 401)] {
            assert_eq!(get_file(&kit, &path, who).await.0, status, "{name}");
        }
        let file = download_as_carla(&kit, name, from, to).await;
        let mut written = Vec::new();
        let (from, to) = (from.parse().expect("day"), to.parse().expect("day"));
        write_list(&kit.app, list, from, to, &mut written)
            .await
            .expect("written");
        assert_eq!(written, file, "{name}");
    }
    let carla = kit.sign_in("Carla").await;
    for period in [
        "",
        "?from=2027-03-01",
        "?from=2027-03-02&to=2027-03-01",
        "?from=2016-01-01&to=2027-03-01",
        "?from=x&to=y",
    ] {
        let path = format!("/api/staff/downloads/sales.csv{period}");
        let (status, _) = get_file(&kit, &path, &carla).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{period}");
    }
}

/// The paper for the filing holds every row of the file, cell by cell, and under them what the amounts add up to.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_42_the_printed_sales_list_says_the_same_as_the_file(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-01 09:00:00");
    kit.permit(41).await;
    let company = Sold {
        company: Some((
            "Ace Trading Corp.",
            "88 Sample Avenue, Makati",
            "987654321001",
        )),
        ..ana()
    };
    let cancelled = company.sold(&kit).await.0;
    ana().of("Leo", 3).sold(&kit).await;
    kit.at("2027-03-15 10:00:00");
    let paid = rules::amounts(money("400"), None);
    lower(&kit, cancelled, &paid).await;
    // The day after does not belong to the period.
    kit.at("2027-03-16 10:00:00");
    ana().of("Mia", 4).sold(&kit).await;

    let days = ("2027-03-01", "2027-03-15");
    let rows = rows_of(&kit, "sales", days.0, days.1).await;
    assert_eq!(rows.len(), 3);
    let carla = kit.sign_in("Carla").await;
    let path = format!(
        "/api/staff/downloads/sales.pdf?from={}&to={}",
        days.0, days.1
    );
    let (status, pdf) = get_file(&kit, &path, &carla).await;
    assert_eq!(status, StatusCode::OK);
    // A long word may go on in the next line of its cell.
    let close = |text: &str| text.replace([' ', '\u{200b}'], "");
    let said = close(&words_of(&pdf));
    let columns = List::Sales.columns();
    assert!(said.contains(&close(&columns.concat())), "{said}");
    for row in &rows {
        let row = close(&cells(row, columns).concat());
        assert!(said.contains(&row), "{row} in {said}");
    }
    let amounts = [
        "Price before VAT",
        "Discount",
        "Net sales",
        "Sales with VAT",
        "Sales free of VAT",
        "VAT",
        "Total",
    ];
    let totals = amounts.map(|column| sum(&rows, column)).concat();
    assert!(
        said.contains(&format!("Total{totals}")),
        "{totals} in {said}"
    );
    for part in [
        "Test Courts Inc.",
        "VAT Reg TIN",
        "Sales list, 1 March 2027 to 15 March 2027",
        "Page 1 of 1",
    ] {
        assert!(said.contains(&close(part)), "{part} in {said}");
    }
    assert!(!said.contains("Mia"), "{said}");
}
