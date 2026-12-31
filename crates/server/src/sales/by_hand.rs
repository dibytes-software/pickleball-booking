//! Invoices written by hand: which paid bookings still wait for one, and typing its number.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use rules::input;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::bookings::{self, BookingLine, PAGE, Page};
use crate::desk::counter::{Change, Paper, cite};
use crate::error::{Asked, At, Sent, check};
use crate::once::Once;
use crate::{App, Problem};

#[derive(Deserialize)]
pub(super) struct After {
    after: Option<Uuid>,
}

/// GET /api/staff/paper-missing?after=. Paid bookings with neither an emailed invoice nor a paper number.
pub(super) async fn missing(
    State(app): State<App>,
    Asked(asked): Asked<After>,
) -> Result<Json<Page<BookingLine>>, Problem> {
    let mut ids = sqlx::query_scalar!(
        "select b.id from booking b
         where b.paper_needed and b.paper_number is null
           and exists (select from payment p where p.booking_id = b.id and p.decision = 'approved')
           and ($1::uuid is null
             or (b.play_day, b.id) > (select a.play_day, a.id from booking a where a.id = $1))
         order by b.play_day, b.id limit $2",
        asked.after,
        PAGE as i64 + 1
    )
    .fetch_all(&app.db)
    .await?;
    let more = ids.len() > PAGE;
    ids.truncate(PAGE);
    Ok(Json(Page {
        rows: bookings::lines_of(&app.db, &ids).await?,
        next: ids.last().filter(|_| more).map(Uuid::to_string),
    }))
}

/// POST /api/staff/bookings/{code}/paper-number. A number that was typed wrong can be typed again.
pub(super) async fn number(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(sent): Sent<Paper>,
) -> Result<Json<Value>, Problem> {
    let mut wrong = BTreeMap::new();
    let number = check(&mut wrong, "number", input::paper_number(&sent.number));
    if sent.date > rules::day_of(app.clock.now()) {
        wrong.insert("date", "This day has not come yet".to_owned());
    }
    let (Some(number), true) = (number, wrong.is_empty()) else {
        return Err(Problem::fields(wrong));
    };
    let mut change = match Change::begin(&app, once, &code, &sent).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let booking = change.line.id;
    let old = sqlx::query!(
        "select paper_needed, paper_number, paper_date from booking where id = $1",
        booking
    )
    .fetch_one(&mut *change.tx)
    .await?;
    if !old.paper_needed {
        let message = "This booking needs no paper invoice.";
        return Err(Problem::conflict("not_possible", message));
    }
    let paper = Paper {
        number,
        date: sent.date,
    };
    cite(&mut change.tx, booking, &paper).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "booking.paper_number",
        booking: Some(booking),
        old: Some(json!({
            "paper_number": old.paper_number, "paper_date": old.paper_date.map(|d| d.to_jiff()),
        })),
        new: Some(json!({"paper_number": paper.number, "paper_date": paper.date})),
        reason: None,
    };
    change.finish(&me, entry).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::sales::tests::{Sale, ana, approve, code_of};
    use crate::testkit::{As, Kit};

    async fn type_number(kit: &Kit, who: &As, code: &str, body: Value) -> (u16, Value) {
        let path = format!("/api/staff/bookings/{code}/paper-number");
        let (status, answer) = kit.post(&path, who, body).await;
        (status.as_u16(), answer)
    }

    async fn missing(kit: &Kit, who: &As) -> Vec<Value> {
        let (status, page) = kit.get("/api/staff/paper-missing", who).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert_eq!(page["next"], Value::Null);
        let rows = page["rows"].as_array().expect("rows").iter();
        rows.map(|r| r["code"].clone()).collect()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_41_before_the_permit(db: PgPool) {
        let kit = Kit::venue(db).await;
        let ben = kit.sign_in("Ben").await;
        let mut codes = Vec::new();
        for (name, court) in [("Ana Cruz", 1), ("Leo", 2), ("Ramon", 3)] {
            let (booking, receipt) = ana().of(name, court).sold(&kit).await;
            assert_eq!(receipt.number, None);
            codes.push(code_of(&kit, booking).await);
        }
        // Not paid yet, so nothing is missing.
        ana().of("Leo", 4).to_check(&kit).await;
        let mut listed = missing(&kit, &ben).await;
        listed.sort_by_key(Value::to_string);
        let mut expected: Vec<_> = codes.iter().map(|c| json!(c)).collect();
        expected.sort_by_key(Value::to_string);
        assert_eq!(listed, expected);

        let first = json!({"number": " 000123 ", "date": "2027-03-01"});
        let (status, record) = type_number(&kit, &ben, &codes[0], first.clone()).await;
        assert_eq!(status, 200, "{record}");
        assert_eq!(record["paper_number"], "000123");
        assert_eq!(record["paper_date"], "2027-03-01");
        assert_eq!(record["history"][0]["action"], "booking.paper_number");
        assert_eq!(missing(&kit, &ben).await.len(), 2);

        let (status, answer) = type_number(&kit, &ben, &codes[1], first).await;
        assert_eq!((status, &answer["code"]), (409, &json!("number_used")));
        assert_eq!(missing(&kit, &ben).await.len(), 2);
        let used = "select last_number::bigint from number_series where kind = 'invoice'";
        assert_eq!(kit.count(used).await, 0);
    }

    /// "000123" and "123" are one paper, and so are "a-07" and "A-7". The app shows what was typed.
    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_41_one_paper_in_two_spellings(db: PgPool) {
        let kit = Kit::venue(db).await;
        let ben = kit.sign_in("Ben").await;
        let mut codes = Vec::new();
        for court in 1..=3 {
            let booking = ana().of("Ana Cruz", court).sold(&kit).await.0;
            codes.push(code_of(&kit, booking).await);
        }
        sqlx::query("insert into cancelled_paper_number (number) values ('000200')")
            .execute(&kit.admin)
            .await
            .expect("a cancelled number");
        let body = |number: &str| json!({"number": number, "date": "2027-03-01"});
        for (code, number) in codes.iter().zip(["000123", "a-07"]) {
            let (status, record) = type_number(&kit, &ben, code, body(number)).await;
            assert_eq!((status, &record["paper_number"]), (200, &json!(number)));
        }
        for used in ["123", "0123", "A-7", "a-007", "A-07", "200", "00200"] {
            let (status, answer) = type_number(&kit, &ben, &codes[2], body(used)).await;
            let refused = (409, &json!("number_used"));
            assert_eq!((status, &answer["code"]), refused, "{used}");
        }
        for free in ["1230", "10023", "A-70", "A7", "2000", "0", "000"] {
            let (status, answer) = type_number(&kit, &ben, &codes[2], body(free)).await;
            assert_eq!(status, 200, "{free}: {answer}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_40_two_numbers_typed_and_one_missing(db: PgPool) {
        let kit = Kit::venue(db).await;
        let ben = kit.sign_in("Ben").await;
        let mut codes = Vec::new();
        for court in 1..=3 {
            let booking = ana().of("Ana Cruz", court).sold(&kit).await.0;
            codes.push(code_of(&kit, booking).await);
        }
        for (code, number) in codes.iter().zip(["000123", "000124"]) {
            let body = json!({"number": number, "date": "2027-03-01"});
            assert_eq!(type_number(&kit, &ben, code, body).await.0, 200);
        }
        assert_eq!(missing(&kit, &ben).await, [json!(codes[2])]);

        // Typed wrong, typed again: the log has both.
        let again = json!({"number": "000125", "date": "2027-03-01"});
        let (_, record) = type_number(&kit, &ben, &codes[0], again).await;
        let entry = &record["history"][0];
        assert_eq!(entry["old_value"]["paper_number"], "000123");
        assert_eq!(entry["new_value"]["paper_number"], "000125");

        for body in [
            json!({"number": "", "date": "2027-03-01"}),
            json!({"number": "00 12", "date": "2027-03-01"}),
            json!({"number": "000126", "date": "2027-03-02"}),
        ] {
            let (status, answer) = type_number(&kit, &ben, &codes[2], body).await;
            assert_eq!((status, &answer["code"]), (400, &json!("check_fields")));
        }
        // An emailed invoice needs no number on paper.
        kit.permit(0).await;
        let invoiced = ana().of("Leo", 4).sold(&kit).await.0;
        let body = json!({"number": "000127", "date": "2027-03-01"});
        let code = code_of(&kit, invoiced).await;
        assert_eq!(type_number(&kit, &ben, &code, body).await.0, 409);
        assert_eq!(missing(&kit, &ben).await, [json!(codes[2])]);
    }

    /// Approved, reversed and approved again, with another number on paper: the log keeps the first one.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_55_a_second_paper_number_is_logged_with_the_first(db: PgPool) {
        let kit = Kit::venue(db).await;
        let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
        let booking = ana().sold(&kit).await.0;
        let code = code_of(&kit, booking).await;
        let body = |number: &str| json!({"number": number, "date": "2027-03-01"});
        assert_eq!(type_number(&kit, &ben, &code, body("000123")).await.0, 200);
        let path = format!("/api/staff/bookings/{code}/reverse");
        let why = json!({"reason": "Wrong payment"});
        let (status, answer) = kit.post(&path, &carla, why).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        approve(&kit, booking).await;
        assert_eq!(type_number(&kit, &ben, &code, body("000125")).await.0, 200);
        let first = "select count(*) from activity_log where action = 'booking.paper_number'
            and old_value->>'paper_number' = '000123' and new_value->>'paper_number' = '000125'";
        assert_eq!(kit.count(first).await, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn the_list_of_missing_numbers_has_pages_of_50(db: PgPool) {
        let kit = Kit::venue(db).await;
        for day in ["2027-03-03", "2027-03-02", "2027-03-04", "2027-03-05"] {
            for hour in ["18", "19", "20"] {
                for court in 1..=5 {
                    let at: &'static str = format!("{day} {hour}:00").leak();
                    let sale = Sale {
                        hours: vec![at],
                        ..ana().of("Leo", court)
                    };
                    let booking = sale.to_check(&kit).await;
                    approve(&kit, booking).await;
                }
            }
        }
        let ben = kit.sign_in("Ben").await;
        let (_, first) = kit.get("/api/staff/paper-missing", &ben).await;
        let rows = |page: &Value| page["rows"].as_array().expect("rows").clone();
        assert_eq!(rows(&first).len(), 50);
        assert_eq!(rows(&first)[0]["slot"]["day"], "2027-03-02");
        let next = first["next"].as_str().expect("a second page");
        let path = format!("/api/staff/paper-missing?after={next}");
        let (_, second) = kit.get(&path, &ben).await;
        assert_eq!((rows(&second).len(), &second["next"]), (10, &Value::Null));
        let mut codes: Vec<_> = [rows(&first), rows(&second)]
            .concat()
            .iter()
            .map(|r| r["code"].to_string())
            .collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 60);
        let stranger = kit.get("/api/staff/paper-missing", &As::Player).await;
        assert_eq!(stranger.0, StatusCode::UNAUTHORIZED);
    }
}
