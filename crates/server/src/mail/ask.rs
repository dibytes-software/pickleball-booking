//! Asks Resend whether it has taken an email already (FR-57). `send` needs that once Resend no longer recognises a
//! second try: after a day, and after the words have changed.
//!
//! The list of what was sent does not show our tags, so each email to the same address is looked up. A key with "Sending
//! access" may not read any of this. Then nobody can tell, and `send` sends: two emails are better than no invoice.

use std::time::Duration;

use axum::http::StatusCode;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use uuid::Uuid;

use super::letters::Due;
use super::send::{Answer, PATIENCE, pause_of};
use crate::App;

/// For all questions about one email together.
const ALL_PATIENCE: Duration = Duration::from_secs(60);
/// Everybody who sends through this account stands in one list, 100 to a page, the newest first.
const PAGES: usize = 20;
/// Before each question, because everybody who uses this account shares 10 requests a second.
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 200 });
/// Our clock and that of Resend may differ by this.
const CLOCKS: SignedDuration = SignedDuration::from_hours(1);

pub enum Trouble {
    /// This will not change by waiting: the key may not read, or the list is too long.
    CannotTell,
    /// Perhaps with a pause that the service asked for.
    NoAnswer(Option<SignedDuration>),
}

/// What became of this email, if Resend has taken it.
pub async fn taken_before(app: &App, due: &Due, to: &str) -> Result<Option<Answer>, Trouble> {
    let looked = tokio::time::timeout(ALL_PATIENCE, look(app, due, to)).await;
    looked.unwrap_or(Err(Trouble::NoAnswer(None)))
}

async fn look(app: &App, due: &Due, to: &str) -> Result<Option<Answer>, Trouble> {
    let since = due.created_at - CLOCKS;
    let mut path = "/emails?limit=100".to_owned();
    for _ in 0..PAGES {
        let page = get(app, &path).await?;
        let rows = page["data"].as_array().ok_or(Trouble::NoAnswer(None))?;
        for row in rows.iter().filter(|row| !is_older(row, since)) {
            let Some(id) = id_of(row).filter(|_| went_to(row, to)) else {
                continue;
            };
            let email = get(app, &format!("/emails/{id}")).await?;
            if !is_ours(&email, due.id) {
                continue;
            }
            let name = Some(id.to_string());
            match email["last_event"].as_str().unwrap_or_default() {
                // It never left Resend, so it may go out again.
                "failed" | "canceled" => {}
                "bounced" | "suppressed" | "complained" => return Ok(Some(Answer::Lost(name))),
                _ => return Ok(Some(Answer::Taken(name))),
            }
        }
        let last = rows.last().filter(|row| !is_older(row, since));
        match last.and_then(id_of) {
            Some(last) if page["has_more"] == true => {
                path = format!("/emails?limit=100&after={last}");
            }
            _ => return Ok(None),
        }
    }
    Err(Trouble::CannotTell)
}

fn id_of(row: &Value) -> Option<Uuid> {
    row["id"].as_str()?.parse().ok()
}

/// "2026-04-03 22:13:42.674981+00". One that cannot be read counts as new.
fn is_older(row: &Value, than: Timestamp) -> bool {
    let at = row["created_at"].as_str().unwrap_or_default();
    at.parse::<Timestamp>().is_ok_and(|at| at < than)
}

fn went_to(row: &Value, to: &str) -> bool {
    let all = row["to"].as_array().into_iter().flatten();
    let mut all = all.filter_map(Value::as_str);
    all.any(|one| one.eq_ignore_ascii_case(to))
}

fn is_ours(email: &Value, id: Uuid) -> bool {
    let id = id.to_string();
    let mut tags = email["tags"].as_array().into_iter().flatten();
    tags.any(|tag| tag["name"] == "email" && tag["value"] == *id)
}

async fn get(app: &App, path: &str) -> Result<Value, Trouble> {
    tokio::time::sleep(PAUSE).await;
    let request = app
        .http
        .get(format!("{}{path}", app.settings.resend_url))
        .timeout(PATIENCE)
        .bearer_auth(&app.settings.resend_api_key);
    let response = request.send().await.map_err(|_| Trouble::NoAnswer(None))?;
    match response.status() {
        status if status.is_success() => {
            let answer = response.json().await;
            answer.map_err(|_| Trouble::NoAnswer(None))
        }
        StatusCode::TOO_MANY_REQUESTS => Err(Trouble::NoAnswer(pause_of(&response))),
        status if status.is_client_error() => Err(Trouble::CannotTell),
        _ => Err(Trouble::NoAnswer(None)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::send::send_due;
    use super::super::testing::{Fake, Kind, booked, letter, minutes, queued};
    use super::*;
    use crate::testkit::Kit;

    const START: &str = "2027-03-02 17:00";
    /// Later than the day for which Resend recognises a second try.
    const NEXT_DAY: i64 = 25 * 60;

    /// Three emails to Ana whose tries all end like this for more than a day.
    async fn a_day_of(kit: &mut Kit, kind: Kind) -> (Fake, Vec<Uuid>) {
        let fake = Fake::start(kit).await;
        kit.at(START);
        fake.set(kind);
        let mut ids = Vec::new();
        for hour in ["17:00", "18:00", "19:00"] {
            let hour = format!("2027-03-09 {hour}");
            let booking = booked(kit, "to_check", "Ana Cruz", 2, &[&hour]).await;
            ids.push(queued(kit, letter("checking", booking)).await);
        }
        minutes(kit, START, 0..NEXT_DAY).await;
        assert_eq!(kit.count(WAITING).await, 3);
        (fake, ids)
    }

    const WAITING: &str = "select count(*) from email where state = 'waiting'";
    const SENT: &str = "select count(*) from email where state = 'sent'";

    fn times(fake: &Fake, id: Uuid) -> usize {
        let sent = fake.sent();
        sent.iter().filter(|m| m.key == id.to_string()).count()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_what_was_taken_unnoticed_does_not_go_out_again_after_a_day(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::TakesItAndFails).await;
        fake.set(Kind::Fine);
        minutes(&kit, START, NEXT_DAY..NEXT_DAY + 61).await;
        assert_eq!(kit.count(SENT).await, 3);
        for id in ids {
            assert_eq!(times(&fake, id), 1);
            // Reports about it are told by this name.
            let name: String = sqlx::query_scalar("select provider_id from email where id = $1")
                .bind(id)
                .fetch_one(&kit.admin)
                .await
                .expect("name");
            let sent = fake.sent();
            let ours = sent.iter().find(|m| m.key == id.to_string());
            assert_eq!(Some(name), ours.map(|m| m.id.clone()));
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_what_was_never_taken_goes_out_after_a_day(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::OnlyNotesTheKey).await;
        assert!(fake.sent().is_empty());
        fake.set(Kind::Fine);
        minutes(&kit, START, NEXT_DAY..NEXT_DAY + 61).await;
        assert_eq!(kit.count(SENT).await, 3);
        assert!(ids.iter().all(|id| times(&fake, *id) == 1));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_a_key_that_may_only_send_loses_no_email(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::TakesItAndFails).await;
        fake.set(Kind::MayOnlySend);
        minutes(&kit, START, NEXT_DAY..NEXT_DAY + 61).await;
        assert_eq!(kit.count(SENT).await, 3);
        assert!(ids.iter().all(|id| times(&fake, *id) == 2), "nobody knew");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_what_failed_goes_out_again_and_what_bounced_does_not(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::TakesItAndFails).await;
        fake.happened(ids[0], "failed");
        fake.happened(ids[1], "bounced");
        fake.set(Kind::Fine);
        minutes(&kit, START, NEXT_DAY..NEXT_DAY + 61).await;
        let lost = "select count(*) from email where state = 'did_not_arrive'";
        assert_eq!((kit.count(SENT).await, kit.count(lost).await), (2, 1));
        let sent: Vec<_> = ids.iter().map(|id| times(&fake, *id)).collect();
        assert_eq!(sent, [2, 1, 1]);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_a_busy_service_is_asked_about_an_email_again_when_it_says(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at(START);
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-09 17:00"]).await;
        queued(&kit, letter("checking", booking)).await;
        fake.set(Kind::Busy);
        for (second, sent) in [("00", 0), ("06", 0), ("07", 1)] {
            kit.at(&format!("2027-03-03 18:00:{second}"));
            send_due(&kit.app).await.expect("job");
            fake.set(Kind::Fine);
            assert_eq!(fake.sent().len(), sent, "{second}");
        }
    }

    /// The question takes a while, and staff correct the address in that time.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_28_an_address_corrected_during_the_question_counts(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at(START);
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-09 17:00"]).await;
        queued(&kit, letter("checking", booking)).await;
        fake.set(Kind::Slow);
        kit.at("2027-03-03 18:00");
        let corrected = async {
            while fake.asked() == 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            sqlx::query("update booking set email = 'ana.cruz@example.com'")
                .execute(&kit.admin)
                .await
                .expect("corrected");
        };
        let (job, ()) = tokio::join!(send_due(&kit.app), corrected);
        job.expect("job");
        assert!(fake.sent().is_empty(), "not to the old address");
        minutes(&kit, "2027-03-03 18:01", 0..1).await;
        let to: Vec<_> = fake.sent().iter().map(|m| m.body["to"].clone()).collect();
        assert_eq!(to, [serde_json::json!(["ana.cruz@example.com"])]);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_without_an_answer_to_the_question_it_goes_out_after_4_hours(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::Down).await;
        fake.set(Kind::TellsNothing);
        // The first question was 23 hours and 21 minutes after the start.
        minutes(&kit, START, NEXT_DAY..NEXT_DAY + 140).await;
        assert!(fake.sent().is_empty(), "there is still time to ask");
        minutes(&kit, START, NEXT_DAY + 140..NEXT_DAY + 240).await;
        assert_eq!(kit.count(SENT).await, 3);
        assert!(ids.iter().all(|id| times(&fake, *id) == 1));
    }
}
