//! Emails that no click causes: a payment that waits too long, and the list of the day.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;

use super::{Letter, queue};
use crate::{App, Problem, venue};

struct Person {
    id: i32,
    email: String,
}

/// Active people, or only the active owners. Somebody who has not accepted the invitation yet gets nothing: the
/// address could be mistyped, and these emails name players.
async fn staff(db: &mut PgConnection, only_owners: bool) -> sqlx::Result<Vec<Person>> {
    sqlx::query_as!(
        Person,
        r#"select id, email as "email!" from staff
           where switched_off_at is null and email is not null and password_set_at is not null
             and (role = 'owner' or not $1) order by id"#,
        only_owners
    )
    .fetch_all(db)
    .await
}

/// The job behind FR-21: every owner hears once that a payment has waited 30 minutes while the venue was open.
pub async fn waited_long(app: &App) -> Result<(), Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    // A payment that somebody is deciding at this moment is skipped and looked at again in a few seconds.
    let waiting = sqlx::query!(
        r#"select p.id, p.booking_id, coalesce(b.proof_at, p.sent_at) as "since!"
           from booking b join payment p on p.booking_id = b.id
           where b.state = 'to_check' and p.purpose = 'booking' and p.decision is null and p.alerted_at is null
             and coalesce(b.proof_at, p.sent_at) <= $1
           order by b.id for update of b, p skip locked"#,
        (now - SignedDuration::from_mins(30)).to_sqlx()
    )
    .fetch_all(&mut *tx)
    .await?;
    if waiting.is_empty() {
        return Ok(());
    }
    let opening = venue::opening(&mut tx).await?;
    let owners = staff(&mut tx, true).await?;
    for payment in waiting {
        if rules::alert_due_at(payment.since.to_jiff(), &opening).is_none_or(|due| now < due) {
            continue;
        }
        for owner in &owners {
            let letter = Letter {
                kind: "waited_long",
                to: &owner.email,
                booking: Some(payment.booking_id),
                staff: Some(owner.id),
                once: Some(format!("waited_long:{}:{}", payment.id, owner.id)),
                ..Default::default()
            };
            queue(&mut tx, now, letter).await?;
        }
        sqlx::query!(
            "update payment set alerted_at = $2 where id = $1",
            payment.id,
            now.to_sqlx()
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The job behind FR-58: one hour before opening, everybody who works here gets the bookings of the day. After a
/// downtime the list still goes out as long as the venue has not closed.
pub async fn todays_bookings(app: &App) -> Result<(), Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    let open = sqlx::query_scalar!(r#"select opened_at is not null as "open!" from venue"#)
        .fetch_optional(&mut *tx)
        .await?;
    if open != Some(true) {
        return Ok(());
    }
    let opening = venue::opening(&mut tx).await?;
    // The list of a day that opens at midnight leaves on the evening before.
    for at in [now, now + SignedDuration::from_hours(1)] {
        let day = rules::day_of(at);
        let hours = opening.hours(day).zip(opening.morning_list_at(day));
        let due = hours
            .is_some_and(|((_, closes), from)| (from..rules::at_hour(day, closes)).contains(&now));
        if due && first_run(&mut tx, now, day).await? {
            for person in staff(&mut tx, false).await? {
                let letter = Letter {
                    kind: "todays_bookings",
                    to: &person.email,
                    staff: Some(person.id),
                    data: json!({"day": day}),
                    ..Default::default()
                };
                queue(&mut tx, now, letter).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn first_run(
    db: &mut PgConnection,
    now: Timestamp,
    day: jiff::civil::Date,
) -> sqlx::Result<bool> {
    let new = sqlx::query!(
        "insert into job_run (name, period, started_at, done_at) values ('morning_list', $1, $2, $2)
         on conflict do nothing",
        day.to_string(),
        now.to_sqlx()
    )
    .execute(db)
    .await?;
    Ok(new.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::super::send::send_due;
    use super::super::testing::{Fake, Sent, approve, booked, files};
    use super::*;
    use crate::testkit::{Kit, manila};

    const ALERTS: &str = "select count(*) from email where kind = 'waited_long'";

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_24_thirty_minute_alert(db: sqlx::PgPool) {
        let kit = Kit::venue(db).await;
        let proofs = [
            ("2027-03-02 17:00:00", "2027-03-02 17:30:00"),
            ("2027-03-02 23:30:00", "2027-03-03 06:30:00"),
            ("2027-03-03 22:50:00", "2027-03-04 06:20:00"),
        ];
        for (sent, (proof, due)) in (0..).zip(proofs) {
            kit.at(proof);
            booked(
                &kit,
                "to_check",
                "Ana Cruz",
                2,
                &[&format!("2027-03-05 {}:00", 10 + sent)],
            )
            .await;
            let due = manila(due);
            for (at, alerts) in [
                (due - SignedDuration::from_secs(1), sent),
                (due, sent + 1),
                (due + SignedDuration::from_mins(1), sent + 1),
                (due + SignedDuration::from_mins(31), sent + 1),
            ] {
                kit.app.clock.freeze(at);
                waited_long(&kit.app).await.expect("job");
                assert_eq!(kit.count(ALERTS).await, alerts, "proof {proof}, now {at}");
            }
        }
        // Decided at 29:59.
        kit.at("2027-03-04 17:00:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 3, &["2027-03-05 10:00"]).await;
        kit.at("2027-03-04 17:29:59");
        approve(&kit, booking).await;
        kit.at("2027-03-04 18:00:00");
        waited_long(&kit.app).await.expect("job");
        assert_eq!(kit.count(ALERTS).await, 3);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_21_the_owner_gets_one_email(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        for minute in 0..180 {
            kit.app
                .clock
                .freeze(manila("2027-03-02 17:00") + SignedDuration::from_mins(minute));
            waited_long(&kit.app).await.expect("job");
            send_due(&kit.app).await.expect("job");
        }
        let sent = fake.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].body["to"], json!(["carla@example.com"]));
        assert_eq!(sent[0].body["subject"], "A payment has waited 30 minutes");
        let text = sent[0].body["text"].as_str().expect("text");
        for words in [
            "Amount: ₱400.00",
            "Proof arrived: Tue 2 Mar, 5:00 PM",
            "https://courts.example/staff",
        ] {
            assert!(text.contains(words), "{words} in {text}");
        }
    }

    fn table(mail: &Sent) -> Vec<&str> {
        let text = mail.body["text"].as_str().expect("text");
        let rows = text
            .lines()
            .skip_while(|line| *line != "Court, Hours, Name, Booking code");
        rows.skip(1).take_while(|line| !line.is_empty()).collect()
    }

    async fn run(kit: &Kit, at: &str) {
        kit.at(at);
        todays_bookings(&kit.app).await.expect("job");
        send_due(&kit.app).await.expect("job");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_58_morning_list_leaves_one_hour_before_opening(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 09:00");
        let mut codes = Vec::new();
        let bookings: [(&str, i32, &[&str]); 4] = [
            ("Leo", 3, &["2027-03-03 19:00", "2027-03-03 20:00"]),
            ("Mia", 1, &["2027-03-03 07:00"]),
            ("Ana", 2, &["2027-03-03 19:00"]),
            ("Ramon", 1, &["2027-03-04 07:00"]),
        ];
        for (name, court, hours) in bookings {
            let id = booked(&kit, "to_check", name, court, hours).await;
            if name != "Mia" {
                approve(&kit, id).await;
            }
            let code: String = sqlx::query_scalar("select code from booking where id = $1")
                .bind(id)
                .fetch_one(&kit.admin)
                .await
                .expect("code");
            codes.push(code);
        }
        files(&kit).await;
        run(&kit, "2027-03-03 04:59:59").await;
        let before = fake.sent().len();
        run(&kit, "2027-03-03 05:00:00").await;
        run(&kit, "2027-03-03 05:01:00").await;
        run(&kit, "2027-03-03 12:00:00").await;
        let sent = &fake.sent()[before..];
        let to: Vec<_> = sent.iter().map(|m| m.body["to"][0].as_str()).collect();
        let everybody = ["ben@example.com", "mia@example.com", "carla@example.com"];
        assert_eq!(to, everybody.map(Some));
        assert_eq!(
            table(&sent[0]),
            [
                format!("Court 1, 7 to 8 AM, Mia (payment to check), {}", codes[1]),
                format!("Court 2, 7 to 8 PM, Ana, {}", codes[2]),
                format!("Court 3, 7 to 9 PM, Leo, {}", codes[0]),
            ]
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_58_also_without_bookings_and_after_a_downtime(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        run(&kit, "2027-03-03 22:59:59").await;
        assert_eq!(fake.sent().len(), 3, "the venue has not closed yet");
        let text = fake.sent()[0].body["text"].to_string();
        assert!(text.contains("There are no bookings for today"), "{text}");
        run(&kit, "2027-03-04 23:00:00").await;
        assert_eq!(fake.sent().len(), 3, "too late for that day");
        // Who was switched off, and who has not accepted the invitation yet.
        sqlx::raw_sql(
            "update staff set switched_off_at = created_at where name = 'Ben';
             update staff set password_set_at = null where name = 'Mia'",
        )
        .execute(&kit.admin)
        .await
        .expect("staff");
        run(&kit, "2027-03-05 05:00:00").await;
        assert_eq!(fake.sent().len(), 4);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_58_a_day_that_opens_at_midnight(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        sqlx::query("update opening_hours set opens = 0, closes = 24 where weekday = 4")
            .execute(&kit.admin)
            .await
            .expect("hours");
        run(&kit, "2027-03-03 12:00").await;
        run(&kit, "2027-03-03 23:00").await;
        let subjects: Vec<_> = fake
            .sent()
            .iter()
            .map(|m| m.body["subject"].to_string())
            .collect();
        assert_eq!(subjects.len(), 6);
        assert!(subjects[0].contains("Wed 3 Mar") && subjects[5].contains("Thu 4 Mar"));
    }
}
