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
use super::send::PATIENCE;
use crate::App;

/// For all questions about one email together.
const ALL_PATIENCE: Duration = Duration::from_secs(60);
/// Everybody who sends through this account stands in one list, 100 to a page, the newest first.
const PAGES: usize = 20;
/// Our clock and that of Resend may differ by this.
const CLOCKS: SignedDuration = SignedDuration::from_hours(1);

pub enum Trouble {
    /// This will not change by waiting: the key may not read, or the list is too long.
    CannotTell,
    NoAnswer,
}

/// The name that Resend gave this email, if it has taken it.
pub async fn taken_before(app: &App, due: &Due, to: &str) -> Result<Option<String>, Trouble> {
    let looked = tokio::time::timeout(ALL_PATIENCE, look(app, due, to)).await;
    looked.unwrap_or(Err(Trouble::NoAnswer))
}

async fn look(app: &App, due: &Due, to: &str) -> Result<Option<String>, Trouble> {
    let since = due.created_at - CLOCKS;
    let mut path = "/emails?limit=100".to_owned();
    for _ in 0..PAGES {
        let page = get(app, &path).await?;
        let rows = page["data"].as_array().ok_or(Trouble::NoAnswer)?;
        for row in rows.iter().filter(|row| !is_older(row, since)) {
            let Some(id) = id_of(row).filter(|_| went_to(row, to)) else {
                continue;
            };
            if is_ours(&get(app, &format!("/emails/{id}")).await?, due.id) {
                return Ok(Some(id.to_string()));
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
    let request = app
        .http
        .get(format!("{}{path}", app.settings.resend_url))
        .timeout(PATIENCE)
        .bearer_auth(&app.settings.resend_api_key);
    let response = request.send().await.map_err(|_| Trouble::NoAnswer)?;
    match response.status() {
        status if status.is_success() => response.json().await.map_err(|_| Trouble::NoAnswer),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Trouble::CannotTell),
        _ => Err(Trouble::NoAnswer),
    }
}

#[cfg(test)]
mod tests {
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
    async fn fr_57_without_an_answer_to_the_question_the_last_try_sends(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, ids) = a_day_of(&mut kit, Kind::Down).await;
        fake.set(Kind::TellsNothing);
        minutes(&kit, START, NEXT_DAY..2 * NEXT_DAY).await;
        assert!(fake.sent().is_empty(), "there is still time to ask");
        minutes(&kit, START, 2 * NEXT_DAY..3 * 24 * 60).await;
        assert_eq!(kit.count(SENT).await, 3);
        assert!(ids.iter().all(|id| times(&fake, *id) == 1));
    }
}
