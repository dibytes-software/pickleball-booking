//! Documents and their files. Bookings are put into the database as the pages and the counter leave them.

use axum::body::Body;
use axum::http::{Method, StatusCode};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use papers::{Approvals, Buyer, Company, Corrects, Discount, Line, Paper, PaperInvoice, PaperKind};
use rules::{Amounts, Money};
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::*;
use crate::Problem;
use crate::testkit::{As, Kit, manila};
use crate::{bookings, venue};

/// A booking with proof, as a player sends it.
#[derive(Clone)]
pub(super) struct Sale {
    pub name: &'static str,
    pub court: i32,
    pub hours: Vec<&'static str>,
    /// Kind and ID number.
    pub discount: Option<(&'static str, &'static str)>,
    /// Name, address, TIN.
    pub company: Option<(&'static str, &'static str, &'static str)>,
    pub channel: &'static str,
    pub method: &'static str,
}

/// Ana's hour in the examples: Court 2, Wednesday 3 March, 7 to 8 PM, paid by GCash.
pub(super) fn ana() -> Sale {
    Sale {
        name: "Ana Cruz",
        court: 2,
        hours: vec!["2027-03-03 19:00"],
        discount: None,
        company: None,
        channel: "online",
        method: "gcash",
    }
}

impl Sale {
    /// On another court and in another name, so that several fit into one evening.
    pub(super) fn of(self, name: &'static str, court: i32) -> Self {
        Self {
            name,
            court,
            ..self
        }
    }

    /// Puts the booking on the list of payments to check, now.
    pub(super) async fn to_check(&self, kit: &Kit) -> Uuid {
        let now = kit.app.clock.now();
        let hours: Vec<Timestamp> = self.hours.iter().map(|h| manila(h)).collect();
        let ends = *hours.last().expect("hours") + jiff::SignedDuration::from_hours(1);
        let mut tx = kit.app.db.begin().await.expect("begin");
        let prices = venue::prices(&mut tx).await.expect("prices");
        let kind = self.discount.map(|(k, _)| k.parse().expect("a kind"));
        let a = rules::amounts(prices.total(&hours).expect("a price"), kind);
        let id = Uuid::now_v7();
        let code = bookings::new_code(&mut tx).await.expect("code");
        sqlx::query!(
            "insert into booking (id, code, state, channel, name, email, court_id, starts_at, ends_at, play_day,
               listed, before_vat, discount, vat, total, made_at, proof_at, discount_kind, discount_id_number,
               company_name, company_address, company_tin)
             values ($1, $2, 'to_check', $3, $4, 'ana@example.com', $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $14,
               $15, $16, $17, $18, $19)",
            id,
            code,
            self.channel,
            self.name,
            self.court,
            hours[0].to_sqlx(),
            ends.to_sqlx(),
            rules::day_of(hours[0]).to_sqlx(),
            a.listed,
            a.before_vat,
            a.discount,
            a.vat,
            a.total,
            now.to_sqlx(),
            self.discount.map(|(kind, _)| kind),
            self.discount.map(|(_, number)| number),
            self.company.map(|(name, ..)| name),
            self.company.map(|(_, address, _)| address),
            self.company.map(|(.., tin)| tin),
        )
        .execute(&mut *tx)
        .await
        .expect("booking");
        let court = bookings::take_hours(&mut tx, id, Some(self.court), &hours).await;
        assert_eq!(court.expect("hours"), Some(self.court), "the hour is free");
        for hour in &hours {
            let price = prices.price(*hour).expect("a price");
            sqlx::query!(
                "insert into booking_line (booking_id, starts_at, court_id, price) values ($1, $2, $3, $4)",
                id,
                hour.to_sqlx(),
                self.court,
                price
            )
            .execute(&mut *tx)
            .await
            .expect("line");
        }
        let number = (self.method != "cash").then_some("1234 567 890123");
        sqlx::query!(
            "insert into payment (id, booking_id, method, reference_number, amount_due, arrived_on, sent_at)
             values ($1, $2, $3, $4, $5, $6, $7)",
            Uuid::now_v7(),
            id,
            self.method,
            number,
            a.total,
            rules::day_of(now).to_sqlx(),
            now.to_sqlx(),
        )
        .execute(&mut *tx)
        .await
        .expect("payment");
        tx.commit().await.expect("commit");
        id
    }

    /// The same, and Ben approves at once.
    pub(super) async fn sold(&self, kit: &Kit) -> (Uuid, Issued) {
        let booking = self.to_check(kit).await;
        (booking, approve(kit, booking).await)
    }
}

/// What an approval does with the money and the booking, without the commit.
pub(super) async fn decide(db: &mut PgConnection, now: Timestamp, booking: Uuid) -> Issued {
    sqlx::query!("select id from booking where id = $1 for update", booking)
        .fetch_one(&mut *db)
        .await
        .expect("lock");
    sqlx::query!(
        "update payment set decision = 'approved', amount_arrived = amount_due, decided_at = $2,
           decided_by = (select id from staff where name = 'Ben') where booking_id = $1 and purpose = 'booking'",
        booking,
        now.to_sqlx()
    )
    .execute(&mut *db)
    .await
    .expect("decision");
    bookings::confirm(db, now, booking)
        .await
        .expect("confirmed")
}

pub(super) async fn approve(kit: &Kit, booking: Uuid) -> Issued {
    let mut tx = kit.app.db.begin().await.expect("begin");
    let paper = decide(&mut tx, kit.app.clock.now(), booking).await;
    tx.commit().await.expect("commit");
    paper
}

pub(super) fn money(text: &str) -> Money {
    text.parse().expect("money")
}

async fn give_back(kit: &Kit, booking: Uuid, back: &Amounts) -> Result<Option<Issued>, Problem> {
    let mut tx = kit.app.db.begin().await.expect("begin");
    let now = kit.app.clock.now();
    let memo = credit_memo(&mut tx, now, booking, back, "Rain closed the court").await;
    if memo.is_ok() {
        tx.commit().await.expect("commit");
    }
    memo
}

pub(super) async fn code_of(kit: &Kit, booking: Uuid) -> String {
    sqlx::query_scalar("select code from booking where id = $1")
        .bind(booking)
        .fetch_one(&kit.admin)
        .await
        .expect("code")
}

/// Money that Ben sent back.
pub(super) async fn refund(kit: &Kit, booking: Uuid, amount: &str, method: &str, day: &str) {
    sqlx::query(
        "with paid as (update payment set refunded_total = refunded_total + $2::numeric
                       where booking_id = $1 and purpose = 'booking' returning id)
         insert into refund (id, payment_id, amount, method, reference_number, refunded_on, reason, made_at, made_by)
         select gen_random_uuid(), paid.id, $2::numeric, $3, case $3 when 'cash' then null else '9876 543' end,
           $4::date, 'Rain closed the court', $5, s.id from paid, staff s where s.name = 'Ben'",
    )
    .bind(booking)
    .bind(amount)
    .bind(method)
    .bind(day)
    .bind(kit.app.clock.now().to_sqlx())
    .execute(&kit.admin)
    .await
    .expect("refund");
}

/// The page as it is kept.
pub(super) async fn paper(kit: &Kit, document: Uuid) -> Paper {
    let sql = "select content from sales_document where id = $1";
    let content: Json<Paper> = sqlx::query_scalar(sql)
        .bind(document)
        .fetch_one(&kit.admin)
        .await
        .expect("document");
    content.0
}

/// All words of a PDF with single spaces.
pub(super) fn words_of(pdf: &[u8]) -> String {
    let text = pdf_extract::extract_text_from_mem(pdf).expect("a PDF with text");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) async fn get_file(kit: &Kit, path: &str, who: &As) -> (StatusCode, Vec<u8>) {
    let request = kit.request(Method::GET, path, who, Uuid::now_v7());
    kit.raw(request.body(Body::empty()).expect("request")).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_39_numbers_without_gaps(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let mut waiting = Vec::new();
    for court in 1..=4 {
        waiting.push(ana().of("Ana Cruz", court).to_check(&kit).await);
    }
    let (ben, mia) = tokio::join!(approve(&kit, waiting[0]), approve(&kit, waiting[1]));
    let mut both = [ben.number, mia.number];
    both.sort();
    assert_eq!(both, [Some(42), Some(43)]);

    let mut fails = kit.app.db.begin().await.expect("begin");
    let lost = decide(&mut fails, kit.app.clock.now(), waiting[2]).await;
    assert_eq!(lost.number, Some(44));
    fails.rollback().await.expect("rollback");
    assert_eq!(approve(&kit, waiting[3]).await.number, Some(44));
    assert_eq!(kit.count("select count(*) from sales_document").await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_35_each_series_counts_by_itself(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(0).await;
    let mut waiting = Vec::new();
    for hour in ["2027-03-03 18:00", "2027-03-03 19:00", "2027-03-03 20:00"] {
        for court in 1..=5 {
            let sale = Sale {
                hours: vec![hour],
                ..ana().of("Leo", court)
            };
            waiting.push(sale.to_check(&kit).await);
        }
    }
    futures_util::future::join_all(waiting.iter().map(|b| approve(&kit, *b))).await;
    let whole = rules::amounts(money("400"), None);
    let back = waiting.iter().take(6).map(|b| give_back(&kit, *b, &whole));
    futures_util::future::join_all(back).await;
    for (kind, last) in [("invoice", 15), ("credit_memo", 6)] {
        let numbers: Vec<i32> =
            sqlx::query_scalar("select number from sales_document where kind = $1 order by number")
                .bind(kind)
                .fetch_all(&kit.admin)
                .await
                .expect("numbers");
        assert_eq!(numbers, (1..=last).collect::<Vec<_>>(), "{kind}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_40_the_day_of_the_approval_at_midnight(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-01-31 12:00:00");
    kit.permit(41).await;
    let february = Sale {
        hours: vec!["2027-02-10 19:00"],
        ..ana()
    };
    let one = february.clone().of("Ana", 1).to_check(&kit).await;
    let two = february.of("Leo", 2).to_check(&kit).await;
    kit.at("2027-01-31 23:59:59");
    let one = paper(&kit, approve(&kit, one).await.id).await;
    kit.at("2027-02-01 00:00:00");
    let two = paper(&kit, approve(&kit, two).await.id).await;
    assert_eq!(one.date, "31 January 2027");
    assert_eq!(two.date, "1 February 2027");
    let days = "select count(*) from sales_document where (number, issued_on) in ((42, '2027-01-31'), (43, '2027-02-01'))";
    assert_eq!(kit.count(days).await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_43_a_paper_sale_gets_an_invoice_that_cites_it(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-04 09:00:00");
    let sale = Sale {
        channel: "paper",
        method: "cash",
        ..ana()
    };
    let booking = sale.to_check(&kit).await;
    let typed =
        "update booking set paper_number = '000124', paper_date = '2027-03-03' where id = $1";
    sqlx::query(typed)
        .bind(booking)
        .execute(&kit.admin)
        .await
        .expect("paper number");
    let issued = approve(&kit, booking).await;
    let paper = paper(&kit, issued.id).await;
    assert_eq!(issued.number, Some(42));
    assert_eq!(paper.date, "4 March 2027");
    let cited = PaperInvoice {
        number: "000124".into(),
        date: "3 March 2027".into(),
    };
    assert_eq!(paper.paper_invoice, Some(cited));
    let text = words_of(&papers::pdf(&paper).expect("pdf"));
    assert!(text.contains("000124 of 3 March 2027"), "{text}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_34_an_invoice_with_every_item_of_the_table(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    kit.at("2027-03-02 17:12:00");
    let sale = Sale {
        company: Some((
            "Ace Trading Corp.",
            "88 Sample Avenue, Makati",
            "987654321001",
        )),
        ..ana()
    };
    let (_, issued) = sale.sold(&kit).await;
    let expected = Paper {
        kind: PaperKind::Invoice,
        number: Some("000042".into()),
        date: "2 March 2027".into(),
        made_at: manila("2027-03-02 17:12"),
        seller: papers::Seller {
            registered_name: "Test Courts Inc.".into(),
            trade_name: "Test Courts".into(),
            tin: "123-456-789-00000".into(),
            address: "1 Sample Street, Makati City".into(),
        },
        buyer: Buyer {
            name: "Ana Cruz".into(),
            company: Some(Company {
                name: "Ace Trading Corp.".into(),
                address: "88 Sample Avenue, Makati".into(),
                tin: "987-654-321-001".into(),
            }),
        },
        lines: vec![Line {
            text: "Court 2, Wed 3 March 2027, 7 to 8 PM".into(),
            hours: 1,
            price: money("400.00"),
            amount: money("400.00"),
        }],
        before_vat: money("357.14"),
        discount: None,
        vat: money("42.86"),
        total: money("400.00"),
        payments: vec![papers::Payment {
            method: "GCash".into(),
            date: "2 March 2027".into(),
            reference: Some("1234 567 890123".into()),
            amount: money("400.00"),
        }],
        approvals: Some(Approvals {
            certificate: "AC_000_032027_000001".into(),
            certificate_date: "1 February 2027".into(),
            number_range: "000001 to 999999".into(),
            permit: "PERMIT-2027-0001".into(),
        }),
        paper_invoice: None,
        corrects: None,
        sample: false,
        reprint: false,
    };
    assert_eq!(paper(&kit, issued.id).await, expected);

    // The email of the player waits for this very document.
    let email = "select count(*) from email e join sales_document d on d.id = e.document_id where e.kind = 'yours'";
    assert_eq!(kit.count(email).await, 1);
    make_files(&kit.app).await.expect("files");
    let first = pdf(&kit.app, issued.id, false).await.expect("file");
    assert_eq!(first, papers::pdf(&expected).expect("pdf"));
    assert!(!words_of(&first).contains("REPRINT"));

    // What staff open or print is a copy, and says so. Each time.
    let ben = kit.sign_in("Ben").await;
    let path = format!("/api/staff/documents/{}", issued.id);
    for _ in 0..2 {
        let (status, copy) = get_file(&kit, &path, &ben).await;
        assert_eq!(status, StatusCode::OK);
        let text = words_of(&copy);
        assert!(
            text.contains("REPRINT") && text.contains("000042"),
            "{text}"
        );
    }
    for (path, who, status) in [
        (path.as_str(), &As::Player, StatusCode::UNAUTHORIZED),
        ("/api/staff/documents/x", &ben, StatusCode::NOT_FOUND),
        (
            "/api/staff/documents/00000000-0000-7000-8000-000000000009",
            &ben,
            StatusCode::NOT_FOUND,
        ),
    ] {
        assert_eq!(get_file(&kit, path, who).await.0, status, "{path}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn hours_with_two_prices_and_a_legal_discount(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(0).await;
    let athlete = Sale {
        hours: vec!["2027-03-03 14:00", "2027-03-03 15:00", "2027-03-03 16:00"],
        discount: Some(("athlete", "PSC-0099")),
        ..ana()
    };
    let paper = paper(&kit, athlete.sold(&kit).await.1.id).await;
    let lines: Vec<_> = paper
        .lines
        .iter()
        .map(|l| (l.text.as_str(), l.hours, l.amount))
        .collect();
    let expected = [
        ("Court 2, Wed 3 March 2027, 2 to 4 PM", 2, money("600.00")),
        ("Court 2, Wed 3 March 2027, 4 to 5 PM", 1, money("400.00")),
    ];
    assert_eq!(lines, expected);
    let discount = Discount {
        card: "National athlete or coach".into(),
        id_number: "PSC-0099".into(),
        amount: money("178.57"),
        vat_exempt: false,
    };
    assert_eq!(paper.discount, Some(discount));
    assert_eq!((paper.vat, paper.total), (money("85.71"), money("800.00")));
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_12_a_credit_memo_over_the_lost_hour_then_over_the_rest(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let two_hours = Sale {
        hours: vec!["2027-03-03 19:00", "2027-03-03 20:00"],
        ..ana()
    };
    let (booking, invoice) = two_hours.sold(&kit).await;
    let before = paper(&kit, invoice.id).await;
    sqlx::query("update booking_line set lost_at = '2027-03-01T02:00:00Z' where starts_at = '2027-03-03T12:00:00Z'")
        .execute(&kit.admin)
        .await
        .expect("a block");
    let paid = rules::amounts(money("800"), None);
    let lost = rules::part_lost(&paid, money("400"), None);
    let memo = give_back(&kit, booking, &lost)
        .await
        .expect("memo")
        .expect("an invoice");
    let first = paper(&kit, memo.id).await;
    assert_eq!(first.number.as_deref(), Some("000001"));
    assert_eq!(
        (first.before_vat, first.vat, first.total),
        (money("357.15"), money("42.85"), money("400.00"))
    );
    assert_eq!(first.lines[0].text, "Court 2, Wed 3 March 2027, 8 to 9 PM");
    let corrects = Corrects {
        number: "000042".into(),
        date: "1 March 2027".into(),
        reason: "Rain closed the court".into(),
    };
    assert_eq!(first.corrects, Some(corrects));

    // Never more than what is left of the invoice.
    let too_much = give_back(&kit, booking, &paid).await.expect_err("refused");
    assert_eq!(too_much.code, "too_much");
    let rest = rules::amounts(money("400"), None);
    let memo = give_back(&kit, booking, &rest)
        .await
        .expect("memo")
        .expect("an invoice");
    let second = paper(&kit, memo.id).await;
    assert_eq!(memo.number, Some(2));
    assert_eq!(second.lines[0].text, "Court 2, Wed 3 March 2027, 7 to 8 PM");
    papers::pdf(&second).expect("it can be printed");
    // Cancelled in full: there is nothing left to correct, and the invoice still says what it said.
    assert!(
        give_back(&kit, booking, &rest)
            .await
            .expect("nothing")
            .is_none()
    );
    assert_eq!(paper(&kit, invoice.id).await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_paper_that_cannot_be_printed_is_never_saved(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let booking = ana().to_check(&kit).await;
    // A discount without its kind: the sum is right, but the page could not say what was taken off.
    sqlx::query("update booking set before_vat = before_vat + 100, discount = 100")
        .execute(&kit.admin)
        .await
        .expect("a broken booking");
    let mut tx = kit.app.db.begin().await.expect("begin");
    let refused = bookings::confirm(&mut tx, kit.app.clock.now(), booking).await;
    assert_eq!(refused.expect_err("refused").code, "wrong");
    drop(tx);
    let left = ana().of("Leo", 3).sold(&kit).await.1;
    assert_eq!(left.number, Some(42));
    assert_eq!(kit.count("select count(*) from sales_document").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_36_nobody_changes_or_deletes_an_issued_invoice(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let (_, invoice) = ana().sold(&kit).await;
    let before = paper(&kit, invoice.id).await;
    for sql in [
        "update sales_document set total = 1, before_vat = 1, discount = 0, vat = 0",
        "update sales_document set buyer_name = 'Leo'",
        "update sales_document set content = '{}'",
        "delete from sales_document",
        "truncate sales_document cascade",
    ] {
        for (login, db) in [("the app", &kit.app.db), ("the owner", &kit.admin)] {
            assert!(
                sqlx::query(sql).execute(db).await.is_err(),
                "{sql} by {login}"
            );
        }
    }
    assert_eq!(paper(&kit, invoice.id).await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_36_the_saved_file_of_an_invoice_stays_as_it_is(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let (_, invoice) = ana().sold(&kit).await;
    make_files(&kit.app).await.expect("files");
    let before = pdf(&kit.app, invoice.id, false).await.expect("file");
    for sql in [
        "update document_file set pdf = 'another paper'",
        "update document_file set sha256 = sha256('another paper')",
        "delete from document_file",
        "truncate document_file",
    ] {
        let refused = sqlx::query(sql).execute(&kit.app.db).await;
        let refused = refused.expect_err(sql).to_string();
        assert!(refused.contains("permission denied"), "{sql}: {refused}");
    }
    let after = pdf(&kit.app, invoice.id, false).await.expect("file");
    assert_eq!(after, before);
    assert_eq!(kit.count("select count(*) from document_file").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_37_before_the_permit_a_payment_receipt(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (booking, receipt) = ana().sold(&kit).await;
    assert_eq!(receipt.number, None);
    make_files(&kit.app).await.expect("files");
    let text = words_of(&pdf(&kit.app, receipt.id, false).await.expect("file"));
    let sentence = "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX";
    assert!(
        text.contains(sentence) && text.contains("Payment receipt"),
        "{text}"
    );
    assert!(!text.contains("No."), "{text}");
    assert_eq!(
        kit.count("select last_number::bigint from number_series where kind = 'invoice'")
            .await,
        0
    );
    // There is no emailed invoice, so nothing for a credit memo to lower.
    let all = rules::amounts(money("400"), None);
    assert!(
        give_back(&kit, booking, &all)
            .await
            .expect("nothing")
            .is_none()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_clock_that_is_set_back_leaves_no_paper_without_its_file(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-20 17:00:00");
    make_files(&kit.app).await.expect("nothing to draw");
    kit.at("2027-03-02 17:00:00");
    ana().sold(&kit).await;
    make_files(&kit.app).await.expect("files");
    let files = "select count(*) from document_file";
    assert_eq!(kit.count(files).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_single_writer_for_invoice_files(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.permit(41).await;
    let files = "select count(*) from document_file";
    let (_, one) = ana().of("Ana Cruz", 1).sold(&kit).await;
    let (_, two) = ana().of("Leo", 2).sold(&kit).await;
    // Reading a paper before the worker came gives the same bytes and saves nothing.
    let ben = kit.sign_in("Ben").await;
    get_file(&kit, &format!("/api/staff/documents/{}", one.id), &ben).await;
    let early = pdf(&kit.app, one.id, false).await.expect("drawn");
    assert_eq!(kit.count(files).await, 0);

    // One that cannot be drawn does not hold up the others.
    sqlx::query(
        "insert into sales_document (id, kind, booking_id, issued_at, issued_on, buyer_name, listed, before_vat, discount,
           vat, total, vatable_sales, vat_exempt_sales, content)
         select '00000000-0000-7000-8000-000000000001', 'payment_receipt', id, made_at, '2027-03-01', name, 0, 0, 0, 0, 0,
           0, 0, '{}' from booking limit 1",
    )
    .execute(&kit.admin)
    .await
    .expect("a broken document");
    make_files(&kit.app).await.expect("files");
    make_files(&kit.app).await.expect("files again");
    assert_eq!(kit.count(files).await, 2);
    assert_eq!(pdf(&kit.app, one.id, false).await.expect("file"), early);
    let right = "select count(*) from document_file where sha256 = sha256(pdf)";
    assert_eq!(kit.count(right).await, 2);
    assert!(
        pdf(&kit.app, two.id, false)
            .await
            .expect("file")
            .starts_with(b"%PDF")
    );

    // And no other part of the program writes one.
    let mut writers = Vec::new();
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
                let code = std::fs::read_to_string(&path).expect("code");
                let code = code
                    .split("#[cfg(test)]\nmod tests")
                    .next()
                    .unwrap_or_default();
                if code.contains("into document_file") || code.contains("update document_file") {
                    writers.push(path);
                }
            }
        }
    }
    assert_eq!(writers.len(), 1, "{writers:?}");
    assert!(writers[0].ends_with("sales/files.rs"), "{writers:?}");
}
