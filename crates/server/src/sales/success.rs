//! The four success numbers for this month or the last 90 days.

use axum::Json;
use axum::extract::State;
use jiff::ToSpan;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::{Counted, SuccessNumber};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use crate::error::Asked;
use crate::{App, Problem, venue};

#[derive(Clone, Copy, Deserialize)]
enum Length {
    #[serde(rename = "month")]
    Month,
    #[serde(rename = "90d")]
    NinetyDays,
}

#[derive(Deserialize)]
pub(super) struct Period {
    period: Length,
}

/// `Success` in web/src/lib/api.ts.
#[derive(Serialize)]
pub(super) struct Success {
    from: Date,
    to: Date,
    numbers: [SuccessNumber; 4],
}

/// GET /api/staff/success?period=month|90d
pub(super) async fn show(
    State(app): State<App>,
    Asked(asked): Asked<Period>,
) -> Result<Json<Success>, Problem> {
    let to = rules::day_of(app.clock.now());
    let from = match asked.period {
        Length::Month => to.first_of_month(),
        Length::NinetyDays => to.saturating_sub(89.days()),
    };
    let mut db = app.db.acquire().await?;
    let counted = count(&mut db, from, to).await?;
    let numbers = rules::success_numbers(&counted);
    Ok(Json(Success { from, to, numbers }))
}

/// Payments and bookings belong to the day the money arrived.
async fn count(db: &mut PgConnection, from: Date, to: Date) -> Result<Counted, Problem> {
    // The key of court_hour makes this 0. It is counted from the sold hours, so that it would show a failure of that
    // key. Hours still to come count as well.
    let sold_twice = sqlx::query_scalar!(
        r#"select coalesce(sum(times - 1), 0)::bigint as "extra!" from (
             select count(*) as times from booking_line l join booking b on b.id = l.booking_id
             where b.state = 'confirmed' and l.lost_at is null and l.starts_at >= $1
             group by l.court_id, l.starts_at) as sold"#,
        rules::at_hour(from, 0).to_sqlx()
    )
    .fetch_one(&mut *db)
    .await?;
    let paid = sqlx::query!(
        r#"select count(*) as "bookings!", count(*) filter (where b.channel = 'online') as "online!",
             count(*) filter (where b.paper_needed and b.paper_number is null) as "without_number!"
           from payment p join booking b on b.id = p.booking_id
           where p.purpose = 'booking' and p.decision = 'approved' and p.arrived_on between $1 and $2"#,
        from.to_sqlx(),
        to.to_sqlx()
    )
    .fetch_one(&mut *db)
    .await?;
    // Only payments that waited for a clerk. A sale at the counter is decided at once and would flatter the number.
    let decided = sqlx::query!(
        r#"select p.sent_at, p.decided_at as "decided_at!" from payment p join booking b on b.id = p.booking_id
           where p.purpose = 'booking' and p.decision is not null and b.channel = 'online'
             and p.arrived_on between $1 and $2"#,
        from.to_sqlx(),
        to.to_sqlx()
    )
    .fetch_all(&mut *db)
    .await?;
    let opening = venue::opening(db).await?;
    let in_time = decided.iter().filter(|p| {
        rules::is_checked_in_time(p.sent_at.to_jiff(), p.decided_at.to_jiff(), &opening)
    });
    Ok(Counted {
        sold_twice,
        decided: decided.len() as i64,
        decided_in_time: in_time.count() as i64,
        without_number: paid.without_number,
        bookings: paid.bookings,
        bookings_online: paid.online,
    })
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::sales::tests::{Sale, ana, approve};
    use crate::testkit::{As, Kit};

    /// Value and goal of one of the numbers for this month.
    async fn number(kit: &Kit, who: &As, name: &str) -> (String, Value) {
        let (status, answer) = kit.get("/api/staff/success?period=month", who).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let numbers = answer["numbers"].as_array().expect("numbers");
        let one = numbers.iter().find(|n| n["name"] == name).expect("name");
        let value = one["value"].as_str().expect("value").to_owned();
        (value, one["reached"].clone())
    }

    async fn change(kit: &Kit, sql: &'static str) {
        let changed = sqlx::query(sql).execute(&kit.admin).await.expect("change");
        assert!(changed.rows_affected() > 0, "{sql}");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_53_success_numbers(db: PgPool) {
        let kit = Kit::venue(db).await;
        let carla = kit.sign_in("Carla").await;
        for name in ["decided_in_time", "booked_online"] {
            let nothing = ("nothing to count yet".to_owned(), Value::Null);
            assert_eq!(number(&kit, &carla, name).await, nothing);
        }

        // One is sold before the permit, nine after it. One waits through the night, 9 minutes of it open.
        kit.at("2027-03-01 12:00:00");
        let mut waiting = Vec::new();
        for (hour, courts) in [("2027-03-03 19:00", 1..=5), ("2027-03-03 20:00", 1..=4)] {
            for court in courts {
                let sale = Sale {
                    hours: vec![hour],
                    ..ana().of("Leo", court)
                };
                waiting.push(sale.to_check(&kit).await);
            }
        }
        kit.at("2027-03-01 12:10:00");
        approve(&kit, waiting[0]).await;
        kit.permit(0).await;
        for booking in &waiting[1..8] {
            approve(&kit, *booking).await;
        }
        kit.at("2027-03-01 12:10:01");
        approve(&kit, waiting[8]).await;
        kit.at("2027-03-01 22:55:00");
        let night = ana().of("Ana Cruz", 5);
        let night = Sale {
            hours: vec!["2027-03-03 20:00"],
            ..night
        };
        let night = night.to_check(&kit).await;
        kit.at("2027-03-02 06:04:00");
        approve(&kit, night).await;

        let carla = kit.sign_in("Carla").await;
        let is = |value: &str, reached: bool| (value.to_owned(), json!(reached));
        let in_time = "decided_in_time";
        assert_eq!(number(&kit, &carla, in_time).await, is("90%", true));
        change(
            &kit,
            "update payment set decided_at = decided_at + interval '1 second' where id =
               (select id from payment where decided_at = '2027-03-01T04:10:00Z' limit 1)",
        )
        .await;
        assert_eq!(number(&kit, &carla, in_time).await, is("80%", false));

        let without = "without_number";
        assert_eq!(number(&kit, &carla, without).await, is("1", false));
        change(
            &kit,
            "update booking set paper_number = '000123' where paper_needed",
        )
        .await;
        assert_eq!(number(&kit, &carla, without).await, is("0", true));

        change(
            &kit,
            "update booking set channel = 'counter' where id in (select id from booking order by id limit 5)",
        )
        .await;
        let online = "booked_online";
        assert_eq!(number(&kit, &carla, online).await, is("50%", false));
        change(
            &kit,
            "update booking set channel = 'online' where id = (select id from booking order by id limit 1)",
        )
        .await;
        assert_eq!(number(&kit, &carla, online).await, is("60%", true));

        let twice = "no_double_booking";
        assert_eq!(number(&kit, &carla, twice).await, is("0", true));
        change(&kit, "update booking_line set court_id = 1").await;
        assert_eq!(number(&kit, &carla, twice).await, is("8", false));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_49_this_month_or_the_last_90_days(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.at("2027-02-28 23:59:59");
        ana().sold(&kit).await;
        kit.at("2027-03-01 09:00:00");
        let (carla, ben) = (kit.sign_in("Carla").await, kit.sign_in("Ben").await);
        let (_, month) = kit.get("/api/staff/success?period=month", &carla).await;
        assert_eq!(
            (&month["from"], &month["to"]),
            (&json!("2027-03-01"), &json!("2027-03-01"))
        );
        assert_eq!(month["numbers"][3]["reached"], Value::Null);
        let (_, days) = kit.get("/api/staff/success?period=90d", &carla).await;
        assert_eq!(days["from"], "2026-12-02");
        assert_eq!(days["numbers"][3]["value"], "100%");
        for (path, who, status) in [
            ("/api/staff/success?period=year", &carla, 400),
            ("/api/staff/success", &carla, 400),
            ("/api/staff/success?period=month", &ben, 403),
        ] {
            assert_eq!(kit.get(path, who).await.0.as_u16(), status, "{path}");
        }
    }
}
