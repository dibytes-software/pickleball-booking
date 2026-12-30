//! The two approvals of the BIR, the number range, and the switch from payment receipts to emailed invoices.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::response::Response;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use papers::{Buyer, Corrects, Line, Paper, PaperKind, Payment, Seller};
use rules::Money;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgConnection;

use super::files::pdf_answer;
use super::issue::{page, seller, six_digits};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::error::Sent;
use crate::once::Once;
use crate::{App, Problem};

const HIGHEST_NUMBER: i32 = 999_999_999;

/// `Bir` in web/src/lib/api.ts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Bir {
    pub certificate_number: Option<String>,
    pub certificate_date: Option<Date>,
    pub permit_number: Option<String>,
    pub permit_date: Option<Date>,
    pub range_from: i32,
    pub range_to: i32,
    pub last_invoice: i32,
    pub last_credit_memo: i32,
    pub invoices_since: Option<Timestamp>,
}

/// `BirRequest` in web/src/lib/api.ts.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct BirRequest {
    pub certificate_number: Option<String>,
    pub certificate_date: Option<Date>,
    pub permit_number: Option<String>,
    pub permit_date: Option<Date>,
    pub range_from: i32,
    pub range_to: i32,
    pub confirm: bool,
}

/// GET /api/staff/bir
pub(super) async fn show(State(app): State<App>) -> Result<Json<Bir>, Problem> {
    let mut db = app.db.acquire().await?;
    Ok(Json(read(&mut db).await?))
}

/// PUT /api/staff/bir
pub(super) async fn change(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(to): Sent<BirRequest>,
) -> Result<Json<Value>, Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &to).await? {
        return Ok(Json(answer));
    }
    let bir = save(&mut tx, now, &me, to).await?;
    let answer = once.after(&mut tx, &bir).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

async fn read(db: &mut PgConnection) -> Result<Bir, Problem> {
    let r = sqlx::query!(
        r#"select v.certificate_number as "certificate_number?", v.certificate_date as "certificate_date?",
             v.permit_number as "permit_number?", v.permit_date as "permit_date?",
             v.invoices_since as "invoices_since?",
             i.range_from, i.range_to, i.last_number as last_invoice, c.last_number as last_credit_memo
           from number_series i join number_series c on c.kind = 'credit_memo' left join venue v on true
           where i.kind = 'invoice'"#
    )
    .fetch_one(db)
    .await?;
    Ok(Bir {
        certificate_number: r.certificate_number,
        certificate_date: r.certificate_date.map(|d| d.to_jiff()),
        permit_number: r.permit_number,
        permit_date: r.permit_date.map(|d| d.to_jiff()),
        range_from: r.range_from,
        range_to: r.range_to,
        last_invoice: r.last_invoice,
        last_credit_memo: r.last_credit_memo,
        invoices_since: r.invoices_since.map(|t| t.to_jiff()),
    })
}

/// Saves what was typed and, with `confirm`, starts emailed invoices at this moment (GV-42). There is no way back:
/// after the start the numbers can be corrected or replaced by newer ones, but not taken away.
pub(super) async fn save(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    typed: BirRequest,
) -> Result<Bir, Problem> {
    let venue = sqlx::query_scalar!("select only_one from venue for update")
        .fetch_optional(&mut *db)
        .await?;
    if venue.is_none() {
        let message = "Please fill in the venue and tax details in the settings first.";
        return Err(Problem::conflict("setup_missing", message));
    }
    // No approval takes a number while the range changes.
    sqlx::query!("select kind from number_series order by kind for update")
        .fetch_all(&mut *db)
        .await?;
    let old = read(db).await?;
    let to = checked(&old, typed, rules::day_of(now))?;
    let since = old.invoices_since.or(to.confirm.then_some(now));
    sqlx::query!(
        "update venue set certificate_number = $1, certificate_date = $2, permit_number = $3, permit_date = $4,
           invoices_since = $5",
        to.certificate_number,
        to.certificate_date.map(|d| d.to_sqlx()),
        to.permit_number,
        to.permit_date.map(|d| d.to_sqlx()),
        since.map(|t| t.to_sqlx()),
    )
    .execute(&mut *db)
    .await?;
    // Credit memos start in the same range. Later, when invoices move on to a new one, credit memos go on in the
    // old one, because a jump would leave a gap in their series.
    sqlx::query!(
        "update number_series set range_from = $1, range_to = $2
         where kind = 'invoice' or not $3 or (last_number <= $2 and $1 <= last_number + 1)",
        to.range_from,
        to.range_to,
        old.invoices_since.is_some(),
    )
    .execute(&mut *db)
    .await?;
    let new = read(db).await?;
    if let Some((before, after)) = differences(&old, &new) {
        let entry = Entry {
            by: By::Staff(me),
            action: if new.invoices_since == old.invoices_since {
                "tax.changed"
            } else {
                "invoices.started"
            },
            booking: None,
            old: Some(before),
            new: Some(after),
            reason: None,
        };
        activity::write(db, now, entry).await?;
    }
    Ok(new)
}

fn checked(old: &Bir, typed: BirRequest, today: Date) -> Result<BirRequest, Problem> {
    let mut wrong = BTreeMap::new();
    let to = BirRequest {
        certificate_number: approval_number(
            typed.certificate_number,
            "certificate_number",
            &mut wrong,
        ),
        permit_number: approval_number(typed.permit_number, "permit_number", &mut wrong),
        ..typed
    };
    for (name, day) in [
        ("certificate_date", to.certificate_date),
        ("permit_date", to.permit_date),
    ] {
        if day.is_some_and(|d| d > today) {
            wrong.insert(name, "This day has not come yet".to_owned());
        }
    }
    if to.confirm || old.invoices_since.is_some() {
        for (name, there) in [
            ("certificate_number", to.certificate_number.is_some()),
            ("certificate_date", to.certificate_date.is_some()),
            ("permit_number", to.permit_number.is_some()),
            ("permit_date", to.permit_date.is_some()),
        ] {
            if !there {
                wrong
                    .entry(name)
                    .or_insert_with(|| "Emailed invoices need this".to_owned());
            }
        }
    }
    if let Err((name, sentence)) = check_range(old, to.range_from, to.range_to) {
        wrong.insert(name, sentence);
    }
    if wrong.is_empty() {
        Ok(to)
    } else {
        Err(Problem::fields(wrong))
    }
}

/// One line of 3 to 60 characters, as it stands on the paper of the BIR. Nothing typed is nothing.
fn approval_number(
    typed: Option<String>,
    name: &'static str,
    wrong: &mut BTreeMap<&'static str, String>,
) -> Option<String> {
    let value = typed
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())?;
    if !(3..=60).contains(&value.chars().count()) || value.contains(char::is_control) {
        let fix = "Type the number as it stands on the paper, 3 to 60 characters";
        wrong.insert(name, fix.to_owned());
    }
    Some(value)
}

/// A new range must neither repeat a number nor leave one out. So it may begin later than the next number only when
/// the old range is used up.
fn check_range(old: &Bir, from: i32, to: i32) -> Result<(), (&'static str, String)> {
    if (from, to) == (old.range_from, old.range_to) {
        return Ok(());
    }
    if from < 1 {
        return Err(("range_from", "The first number is 1 or higher".into()));
    }
    if to < from || to > HIGHEST_NUMBER {
        let sentence = "The last number is not lower than the first one and has at most 9 digits";
        return Err(("range_to", sentence.into()));
    }
    let last = old.last_invoice;
    if last == 0 {
        return Ok(());
    }
    if to <= last {
        let sentence = format!(
            "Number {} is used already. Type a higher one",
            six_digits(last)
        );
        return Err(("range_to", sentence));
    }
    if from > last + 1 && last < old.range_to {
        let sentence = format!(
            "The numbers {} to {} are not used yet, and none may be left out",
            six_digits(last + 1),
            six_digits(old.range_to)
        );
        return Err(("range_from", sentence));
    }
    Ok(())
}

/// Only what changed, old and new. None when nothing did.
fn differences(old: &Bir, new: &Bir) -> Option<(Value, Value)> {
    let fields = |bir: &Bir| match serde_json::to_value(bir) {
        Ok(Value::Object(fields)) => fields,
        _ => Map::new(),
    };
    let (old, new) = (fields(old), fields(new));
    let changed = |of: &Map<String, Value>, other: &Map<String, Value>| {
        let differs = of
            .iter()
            .filter(|(name, value)| other.get(*name) != Some(*value));
        Value::Object(differs.map(|(n, v)| (n.clone(), v.clone())).collect())
    };
    (old != new).then(|| (changed(&old, &new), changed(&new, &old)))
}

/// The samples for the filing (FR-42): the venue's own details, an invented buyer, and never a real number.
pub(super) async fn sample(app: App, kind: PaperKind) -> Result<Response, Problem> {
    let mut db = app.db.acquire().await?;
    let seller = seller(&mut db).await?.unwrap_or_else(|| Seller {
        registered_name: "Sample Courts Inc.".into(),
        trade_name: "Sample Courts".into(),
        tin: "000-000-000-00000".into(),
        address: "1 Sample Street, Makati City".into(),
    });
    drop(db);
    let paper = sample_paper(kind, seller, app.clock.now());
    let drawn = tokio::task::spawn_blocking(move || papers::pdf(&paper)).await;
    match drawn {
        Ok(Ok(pdf)) => Ok(pdf_answer("sample.pdf", pdf)),
        _ => Err(Problem::broken("sample paper")),
    }
}

fn sample_paper(kind: PaperKind, seller: Seller, now: Timestamp) -> Paper {
    let price = Money::new(400_00, 2);
    let date = rules::words::long_date(rules::day_of(now));
    let buyer = Buyer {
        name: "Ana Sample".into(),
        company: None,
    };
    let line = Line {
        text: format!("Court 1, {date}, 7 to 8 PM"),
        hours: 1,
        price,
        amount: price,
    };
    let is_memo = kind == PaperKind::CreditMemo;
    let payment = Payment {
        method: "GCash".into(),
        date: date.clone(),
        reference: Some("SAMPLE".into()),
        amount: price,
    };
    Paper {
        payments: if is_memo { vec![] } else { vec![payment] },
        corrects: is_memo.then(|| Corrects {
            number: "SAMPLE".into(),
            date,
            reason: "The venue closed the court".into(),
        }),
        sample: true,
        ..page(
            kind,
            now,
            seller,
            buyer,
            vec![line],
            &rules::amounts(price, None),
        )
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::json;
    use sqlx::PgPool;

    use super::*;
    use crate::sales::tests::{ana, approve, get_file, paper, words_of};
    use crate::testkit::{As, Kit, manila};

    fn carla() -> Me {
        Me {
            id: 3,
            name: "Carla".into(),
            role: "owner".into(),
            password_due: false,
            signed_in_until: manila("2027-03-01 21:00"),
        }
    }

    fn both_numbers() -> BirRequest {
        BirRequest {
            certificate_number: Some(" AC_000_032027_000001 ".into()),
            certificate_date: Some("2027-02-01".parse().expect("a day")),
            permit_number: Some("PERMIT-2027-0001".into()),
            permit_date: Some("2027-02-20".parse().expect("a day")),
            range_from: 1,
            range_to: 100_000,
            confirm: true,
        }
    }

    /// The owner saves the page, after the code was checked.
    async fn save_page(kit: &Kit, to: BirRequest) -> Result<Bir, Problem> {
        let mut tx = kit.app.db.begin().await.expect("begin");
        let bir = save(&mut tx, kit.app.clock.now(), &carla(), to).await?;
        tx.commit().await.expect("commit");
        Ok(bir)
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_42_the_switch(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.at("2027-03-01 13:00:00");
        let mut waiting = Vec::new();
        for court in 1..=4 {
            waiting.push(ana().of("Ana Cruz", court).to_check(&kit).await);
        }
        let only_one = BirRequest {
            permit_number: None,
            permit_date: None,
            confirm: false,
            ..both_numbers()
        };
        let bir = save_page(&kit, only_one.clone()).await.expect("saved");
        assert_eq!(bir.invoices_since, None);
        assert_eq!(approve(&kit, waiting[0]).await.number, None);
        // Confirming with only one of them is refused and starts nothing.
        let half = BirRequest {
            confirm: true,
            ..only_one
        };
        let refused = save_page(&kit, half).await.expect_err("refused");
        let missing: Vec<_> = refused.fields.keys().copied().collect();
        assert_eq!(missing, ["permit_date", "permit_number"]);

        kit.at("2027-03-01 13:59:59");
        assert_eq!(approve(&kit, waiting[1]).await.number, None);
        kit.at("2027-03-01 14:00:00");
        let bir = save_page(&kit, both_numbers()).await.expect("saved");
        assert_eq!(bir.invoices_since, Some(manila("2027-03-01 14:00")));
        let first = approve(&kit, waiting[2]).await;
        assert_eq!(first.number, Some(1));
        let approvals = paper(&kit, first.id).await.approvals.expect("both numbers");
        assert_eq!(approvals.certificate, "AC_000_032027_000001");
        assert_eq!(approvals.permit, "PERMIT-2027-0001");
        assert_eq!(approvals.number_range, "000001 to 100000");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_38_no_way_back_and_older_sales_stay_as_they_are(db: PgPool) {
        let kit = Kit::venue(db).await;
        let (_, receipt) = ana().sold(&kit).await;
        kit.at("2027-03-01 14:00:00");
        save_page(&kit, both_numbers()).await.expect("saved");
        let older = "select count(*) from booking where paper_needed and paper_number is null";
        assert_eq!(kit.count(older).await, 1);
        assert_eq!(receipt.number, None);

        // The start stays, whatever is typed later, and the numbers cannot be emptied.
        kit.at("2027-03-02 09:00:00");
        let newer = BirRequest {
            permit_number: Some("PERMIT-2027-0002".into()),
            confirm: false,
            ..both_numbers()
        };
        let bir = save_page(&kit, newer).await.expect("a newer permit");
        assert_eq!(bir.invoices_since, Some(manila("2027-03-01 14:00")));
        let emptied = BirRequest {
            certificate_number: Some("  ".into()),
            confirm: false,
            ..both_numbers()
        };
        let refused = save_page(&kit, emptied).await.expect_err("refused");
        assert!(refused.fields.contains_key("certificate_number"));

        // Each change is in the log with the old and the new value, and only what changed.
        let log: Vec<(String, Value, Value)> =
            sqlx::query_as("select action, old_value, new_value from activity_log order by id")
                .fetch_all(&kit.admin)
                .await
                .expect("log");
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].0, "invoices.started");
        assert_eq!(log[0].1["permit_number"], Value::Null);
        assert_eq!(log[0].2["permit_number"], "PERMIT-2027-0001");
        assert_eq!(log[1].0, "tax.changed");
        assert_eq!(log[1].1, json!({"permit_number": "PERMIT-2027-0001"}));
        assert_eq!(log[1].2, json!({"permit_number": "PERMIT-2027-0002"}));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_new_range_when_the_old_one_is_used_up(db: PgPool) {
        let kit = Kit::venue(db).await;
        let range = |from, to| BirRequest {
            range_from: from,
            range_to: to,
            ..both_numbers()
        };
        save_page(&kit, range(1, 2)).await.expect("saved");
        let mut waiting = Vec::new();
        for court in 1..=4 {
            waiting.push(ana().of("Leo", court).to_check(&kit).await);
        }
        approve(&kit, waiting[0]).await;
        // Number 2 is still free.
        let refused = save_page(&kit, range(501, 900)).await.expect_err("a gap");
        assert!(refused.fields.contains_key("range_from"));
        let refused = save_page(&kit, range(1, 1)).await.expect_err("used");
        assert!(refused.fields.contains_key("range_to"));
        approve(&kit, waiting[1]).await;

        // Used up: nothing is approved without a number, and nothing is half done.
        let mut tx = kit.app.db.begin().await.expect("begin");
        let now = kit.app.clock.now();
        let full = crate::bookings::confirm(&mut tx, now, waiting[2]).await;
        assert_eq!(full.expect_err("no number").code, "numbers_used_up");
        drop(tx);
        save_page(&kit, range(501, 900))
            .await
            .expect("the next range");
        let next = approve(&kit, waiting[2]).await;
        assert_eq!(next.number, Some(501));
        let approvals = paper(&kit, next.id).await.approvals.expect("numbers");
        assert_eq!(approvals.number_range, "000501 to 000900");
        assert_eq!(approve(&kit, waiting[3]).await.number, Some(502));
        // Credit memos have used none of theirs, so they still begin at 1.
        let memos = "select range_from::bigint from number_series where kind = 'credit_memo'";
        assert_eq!(kit.count(memos).await, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_42_samples_without_a_real_number(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.permit(41).await;
        ana().sold(&kit).await;
        let (carla, ben) = (kit.sign_in("Carla").await, kit.sign_in("Ben").await);
        for (file, title) in [
            ("invoice", "Invoice"),
            ("credit-memo", "Credit memo"),
            ("payment-receipt", "Payment receipt"),
        ] {
            let path = format!("/api/staff/bir/samples/{file}.pdf");
            assert_eq!(get_file(&kit, &path, &ben).await.0, StatusCode::FORBIDDEN);
            let (status, pdf) = get_file(&kit, &path, &carla).await;
            assert_eq!(status, StatusCode::OK, "{file}");
            let text = words_of(&pdf);
            assert!(text.contains("SAMPLE") && text.contains(title), "{text}");
            for real in ["000042", "AC_000_032027_000001", "PERMIT-2027-0001"] {
                assert!(!text.contains(real), "{real} in {text}");
            }
        }
        assert_eq!(kit.count("select count(*) from sales_document").await, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn the_page_shows_what_is_saved_and_a_change_asks_for_a_code(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.permit(41).await;
        let carla = kit.sign_in("Carla").await;
        let (status, bir) = kit.get("/api/staff/bir", &carla).await;
        assert_eq!(status, StatusCode::OK);
        let expected = json!({
            "certificate_number": "AC_000_032027_000001", "certificate_date": "2027-02-01",
            "permit_number": "PERMIT-2027-0001", "permit_date": "2027-02-20",
            "range_from": 1, "range_to": 999_999, "last_invoice": 41, "last_credit_memo": 0,
            "invoices_since": "2027-03-01T01:00:00Z",
        });
        assert_eq!(bir, expected);
        let ben = kit.sign_in("Ben").await;
        for (who, code) in [(&As::Player, 401), (&ben, 403), (&carla, 403)] {
            let body = serde_json::to_value(both_numbers()).expect("body");
            let once = uuid::Uuid::now_v7();
            let (status, _) = kit
                .send(Method::PUT, "/api/staff/bir", who, once, body)
                .await;
            assert_eq!(status.as_u16(), code);
        }
        let (_, after) = kit.get("/api/staff/bir", &carla).await;
        assert_eq!(after, expected);
        // Before the first step of the setup there is nothing to show, and nothing to save it to.
        sqlx::raw_sql("delete from venue")
            .execute(&kit.admin)
            .await
            .expect("no venue");
        let (_, empty) = kit.get("/api/staff/bir", &carla).await;
        assert_eq!(empty["certificate_number"], Value::Null);
        let refused = save_page(&kit, both_numbers()).await.expect_err("refused");
        assert_eq!(refused.code, "setup_missing");
    }
}
