//! The closing totals of a day.

use axum::Json;
use axum::extract::State;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::{ClosingTotals, MethodTotal};
use serde::Serialize;

use crate::error::At;
use crate::{App, Problem};

/// `MoneyDay` in web/src/lib/api.ts.
#[derive(Serialize)]
pub(super) struct MoneyDay {
    day: Date,
    #[serde(flatten)]
    totals: ClosingTotals,
}

/// GET /api/staff/money/{day}
pub(super) async fn show(
    State(app): State<App>,
    At(day): At<Date>,
) -> Result<Json<MoneyDay>, Problem> {
    // Money in is what a clerk has seen arrive, also for a payment that was then rejected: its refund counts as money
    // out, and the sums have to agree with the wallet. A payment nobody has checked yet has no such amount.
    let rows = sqlx::query!(
        r#"select method as "method!", sum(came_in) as "came_in!", sum(went_out) as "went_out!"
           from (select method, amount_arrived as came_in, 0 as went_out from payment
                 where arrived_on = $1 and amount_arrived is not null
                 union all select method, 0, amount from refund where refunded_on = $1) as moved
           group by method"#,
        day.to_sqlx()
    )
    .fetch_all(&app.db)
    .await?;
    let rows: Result<Vec<_>, Problem> = rows
        .into_iter()
        .map(|r| {
            let method = r.method.parse();
            Ok(MethodTotal {
                method: method.map_err(|_| Problem::broken("an unknown payment method"))?,
                came_in: rules::two_places(r.came_in),
                went_out: rules::two_places(r.went_out),
            })
        })
        .collect();
    let totals = rules::closing_totals(&rows?);
    Ok(Json(MoneyDay { day, totals }))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::sales::tests::{Sale, ana, approve, refund};
    use crate::testkit::{As, Kit};

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_54_closing_totals(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.at("2027-03-02 18:00:00");
        let earlier = ana().of("Leo", 5).sold(&kit).await.0;
        kit.at("2027-03-03 12:00:00");
        let counter = Sale {
            channel: "counter",
            method: "cash",
            ..ana()
        };
        let two_prices = Sale {
            hours: vec!["2027-03-03 15:00", "2027-03-03 16:00"],
            ..counter.clone()
        };
        let senior = Sale {
            discount: Some(("senior", "OSCA-12345")),
            ..ana()
        };
        counter.clone().of("Ben", 1).sold(&kit).await;
        counter.of("Mia", 2).sold(&kit).await;
        two_prices.sold(&kit).await;
        ana().of("Ana Cruz", 3).sold(&kit).await;
        senior.of("Ramon", 4).sold(&kit).await;
        let athlete = Sale {
            hours: vec!["2027-03-03 20:00"],
            discount: Some(("athlete", "PSC-0099")),
            method: "maya",
            ..ana()
        };
        athlete.sold(&kit).await;
        refund(&kit, earlier, "400.00", "gcash", "2027-03-03").await;
        // Nobody has checked this one yet, so nobody knows whether the money is there.
        let unchecked = Sale {
            hours: vec!["2027-03-03 21:00"],
            ..ana()
        };
        let unchecked = unchecked.to_check(&kit).await;

        let ben = kit.sign_in("Ben").await;
        let (status, day) = kit.get("/api/staff/money/2027-03-03", &ben).await;
        assert_eq!(status, StatusCode::OK);
        let expected = json!({
            "day": "2027-03-03",
            "methods": [
                {"method": "cash", "came_in": "1500.00", "went_out": "0.00"},
                {"method": "gcash", "came_in": "685.71", "went_out": "400.00"},
                {"method": "maya", "came_in": "320.00", "went_out": "0.00"},
                {"method": "bank", "came_in": "0.00", "went_out": "0.00"},
            ],
            "came_in": "2505.71", "went_out": "400.00", "net": "2105.71",
        });
        assert_eq!(day, expected);

        // Approved the next day, the money still counts for the day it arrived.
        kit.at("2027-03-04 07:00:00");
        approve(&kit, unchecked).await;
        let ben = kit.sign_in("Ben").await;
        let (_, day) = kit.get("/api/staff/money/2027-03-03", &ben).await;
        assert_eq!(day["net"], "2505.71");
        let (_, next) = kit.get("/api/staff/money/2027-03-04", &ben).await;
        assert_eq!(next["came_in"], "0.00");

        assert_eq!(kit.get("/api/staff/money/today", &ben).await.0, 404);
        let stranger = kit.get("/api/staff/money/2027-03-03", &As::Player).await;
        assert_eq!(stranger.0, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_wrong_amount_that_arrived_and_went_back_leaves_nothing(db: PgPool) {
        let kit = Kit::venue(db).await;
        let booking = ana().to_check(&kit).await;
        sqlx::query(
            "update payment set decision = 'rejected', reject_reason = 'wrong_amount', amount_arrived = 300,
               decided_at = sent_at",
        )
        .execute(&kit.admin)
        .await
        .expect("rejected");
        refund(&kit, booking, "300.00", "gcash", "2027-03-01").await;
        let ben = kit.sign_in("Ben").await;
        let (_, day) = kit.get("/api/staff/money/2027-03-01", &ben).await;
        let sums = ["came_in", "went_out", "net"].map(|name| day[name].clone());
        assert_eq!(sums, ["300.00", "300.00", "0.00"].map(Value::from));
    }
}
