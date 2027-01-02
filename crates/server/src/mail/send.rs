//! Hands waiting emails to Resend (FR-57).
//!
//! Taking an email from the table already plans its next try. So whatever happens after that, a crash, a lost answer
//! or a service that is down, the email comes up again by itself. The email's id is the Idempotency-Key, and Resend
//! remembers it for 24 hours, so a second try with the same words does not become a second email.
//!
//! With other words Resend refuses the key and does not say whether the earlier try went out. Its signed report does,
//! and marks the email (`reports`). So the email waits for one more pause, and then goes out with a new key. Before a try
//! that Resend would not recognise, with such a key or after that day, we ask whether it has the email (`ask`).

use std::time::Duration;

use axum::http::{StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use uuid::Uuid;

use super::ask::{self, Trouble};
use super::letters::{self, Due, File, Mail};
use crate::{App, Problem, venues};

const GIVE_UP_AFTER: SignedDuration = SignedDuration::from_hours(3 * 24);
/// Shorter than the first pause, so that a slow try is over before the next one begins.
pub const PATIENCE: Duration = Duration::from_secs(20);
/// Resend takes 10 requests a second from one team, which is all venues together. The job of each runs once a second, one
/// email after the other.
const PER_RUN: usize = 8;
/// So many emails of one kind leave a venue within a day. All venues send through one account at Resend, so none may use
/// it up for the others. Each kind counts for itself, because strangers can cause some of them, and those must not hold
/// up an invoice. On a busy day there are 130 of all kinds together.
const OF_A_KIND: i64 = 300;
/// After so many that did not arrive, no more of those that strangers can cause leave that day (`lost_too_many`).
const LOST: i64 = 5;
const A_DAY: SignedDuration = SignedDuration::from_hours(24);
/// Resend recognises a second try for 24 hours. This leaves it an hour to spare.
const KEY_LASTS: SignedDuration = SignedDuration::from_hours(23);
/// So long an email waits for the answer whether it went out before. An invoice that is days late is worse than a second
/// email.
const ASK_FOR: SignedDuration = SignedDuration::from_hours(4);

/// The job: everything that is due, the oldest first.
pub async fn send_due(app: &App) -> Result<(), Problem> {
    for _ in 0..(PER_RUN / app.all().len()).max(1) {
        if !send_next(app).await? {
            break;
        }
    }
    Ok(())
}

/// False: nothing is due, or the service is in trouble and the others can wait too.
async fn send_next(app: &App) -> Result<bool, Problem> {
    let now = app.clock.now();
    let Some(due) = claim(app, now).await? else {
        return Ok(false);
    };
    // After a decision that was taken back, people have to know that we are checking again.
    let again = matches!(due.data["why"].as_str(), Some("reversed" | "taken_back"));
    if !again && lost_too_many(app, now, &due).await? {
        tracing::warn!(
            kind = due.kind,
            "email dropped, too many did not arrive today"
        );
        finish(app, due.id, "not_sent", None, None).await?;
        return Ok(true);
    }
    if let Some(free) = next_place(app, now, &due).await? {
        tracing::warn!(kind = due.kind, "this venue has sent its share of today");
        // By tomorrow nobody needs to read that we are checking, and the invoice of that booking would wait for it.
        if due.kind == "checking" && !again {
            finish(app, due.id, "not_sent", None, None).await?;
        } else {
            wait(app, &due, Some(free)).await?;
        }
        return Ok(true);
    }
    // The question can take a minute, so the letter is written after it, from what is true then.
    let before = went_before(app, now, &due).await?;
    let now = app.clock.now();
    let answer = match before {
        Some(answer) => answer,
        None => write_and_hand_over(app, now, &due).await?,
    };
    match answer {
        Answer::Taken(name) => finish(app, due.id, "sent", Some(now), name).await?,
        Answer::Lost(name) => finish(app, due.id, "did_not_arrive", Some(now), name).await?,
        Answer::Refused => finish(app, due.id, "not_sent", None, None).await?,
        Answer::KeyUsed => {
            new_key(app, due.id).await?;
            wait(app, &due, None).await?;
        }
        Answer::Later(pause) => {
            wait(app, &due, pause.map(|pause| now + pause)).await?;
            return Ok(false);
        }
    }
    Ok(true)
}

async fn write_and_hand_over(app: &App, now: Timestamp, due: &Due) -> sqlx::Result<Answer> {
    let written = {
        let mut db = app.db.acquire().await?;
        letters::write(app, &mut db, now, due).await
    };
    Ok(match written {
        Ok(Some(mail)) => hand_over(app, due, &mail).await,
        Ok(None) => {
            tracing::info!(kind = due.kind, "email dropped, it is no longer true");
            Answer::Refused
        }
        // The log already has the reason.
        Err(_) => Answer::Later(None),
    })
}

/// Before a try that Resend would not recognise: what it says about this email. `None`: the email may leave.
async fn went_before(app: &App, now: Timestamp, due: &Due) -> sqlx::Result<Option<Answer>> {
    if due.data["key"].is_null() && now < due.created_at + KEY_LASTS {
        return Ok(None);
    }
    let s = &app.settings;
    let to = match &s.mail_only_to {
        None if s.test_copy => None,
        only => due.to.as_ref().map(|real| only.as_ref().unwrap_or(real)),
    };
    let Some(to) = to else {
        return Ok(None);
    };
    match ask::taken_before(app, due, to).await {
        Ok(answer) => return Ok(answer),
        Err(Trouble::CannotTell) => {}
        Err(Trouble::NoAnswer(pause)) => {
            let last_try = due.next_try_at >= due.created_at + GIVE_UP_AFTER;
            if !last_try && now < first_asked(app, now, due).await? + ASK_FOR {
                tracing::warn!(kind = due.kind, "the mail service did not answer");
                return Ok(Some(Answer::Later(pause)));
            }
        }
    }
    tracing::warn!(
        kind = due.kind,
        "sent without knowing whether it went out before"
    );
    Ok(None)
}

/// Since when this email waits for an answer.
async fn first_asked(app: &App, now: Timestamp, due: &Due) -> sqlx::Result<Timestamp> {
    let known = due.data["asked_at"].as_str();
    if let Some(at) = known.and_then(|at| at.parse().ok()) {
        return Ok(at);
    }
    sqlx::query!(
        "update email set data = data || jsonb_build_object('asked_at', $2::text) where id = $1 and state = 'waiting'",
        due.id,
        now.to_string()
    )
    .execute(&app.db)
    .await?;
    Ok(now)
}

/// Takes the oldest email that is due. The pauses are those of DATA.md: 1, 5, 15 and 60 minutes, then every hour.
///
/// An email whose PDF is not made yet stays where it is, and "We are checking your payment" always leaves before
/// what comes after it for the same booking. A player's address is the one of the booking as it is now,
/// so a corrected mistake counts for emails that still wait. Without an address there, nothing goes out.
async fn claim(app: &App, now: Timestamp) -> sqlx::Result<Option<Due>> {
    let row = sqlx::query!(
        r#"with due as (
             select w.id from email w
             where w.state = 'waiting' and w.next_try_at <= $1
               and (w.document_id is null or w.created_at <= $2
                 or exists (select from document_file f where f.document_id = w.document_id))
               and not exists (select from email c where c.booking_id = w.booking_id and c.kind = 'checking'
                 and c.state = 'waiting' and w.staff_id is null and (c.created_at, c.id) < (w.created_at, w.id))
             order by w.created_at, w.id limit 1 for update skip locked)
           update email e set tries = e.tries + 1,
             next_try_at = $1::timestamptz + case e.tries when 0 then interval '1 minute' when 1 then interval '5 minutes'
               when 2 then interval '15 minutes' else interval '1 hour' end,
             to_address = case when e.booking_id is null or e.staff_id is not null then e.to_address
               else (select b.email from booking b where b.id = e.booking_id) end
           from due where e.id = due.id
           returning e.id, e.kind, e.to_address, e.booking_id, e.document_id, e.data, e.created_at,
             e.next_try_at as "next_try_at!",
             exists (select from email n where (n.booking_id = e.booking_id or (n.booking_id is null and e.booking_id is null))
               and n.kind = e.kind and n.staff_id is not distinct from e.staff_id
               and (n.created_at, n.id) > (e.created_at, e.id)
               and (e.document_id is null or n.document_id <> e.document_id)) as "newer!",
             exists (select from staff s where s.id = e.staff_id and s.switched_off_at is not null) as "switched_off!""#,
        now.to_sqlx(),
        (now - GIVE_UP_AFTER).to_sqlx(),
    )
    .fetch_optional(&app.db)
    .await?;
    Ok(row.map(|r| Due {
        id: r.id,
        kind: r.kind,
        to: r.to_address,
        booking: r.booking_id,
        document: r.document_id,
        data: r.data,
        created_at: r.created_at.to_jiff(),
        next_try_at: r.next_try_at.to_jiff(),
        newer: r.newer,
        switched_off: r.switched_off,
    }))
}

/// Anybody can send a proof with an address that does not exist. We answer "We are checking your payment", and later a
/// clerk rejects it. Resend pauses an account, which is that of all venues, when more than 4 % do not arrive. So after a
/// few that were lost, these two leave only if the first one for the same booking has arrived. The player sees both on
/// the page of the booking too.
async fn lost_too_many(app: &App, now: Timestamp, due: &Due) -> sqlx::Result<bool> {
    if !matches!(due.kind.as_str(), "checking" | "not_accepted") {
        return Ok(false);
    }
    sqlx::query_scalar!(
        r#"select count(*) >= $2 and not exists (select from email c
             where c.booking_id = $3 and c.kind = 'checking' and c.state = 'delivered') as "many!"
           from email where kind in ('checking', 'not_accepted') and sent_at > $1 and state = 'did_not_arrive'"#,
        (now - A_DAY).to_sqlx(),
        LOST * i64::from(app.settings.limits_times()),
        due.booking,
    )
    .fetch_one(&app.db)
    .await
}

/// When the next email of this kind may leave, if the share of this venue is used up. Only emails that left count. Links
/// for a forgotten password, which strangers can ask for, do not hold up invitations.
async fn next_place(app: &App, now: Timestamp, due: &Due) -> sqlx::Result<Option<Timestamp>> {
    let share = OF_A_KIND * i64::from(app.settings.limits_times());
    let first = sqlx::query_scalar!(
        r#"select sent_at as "at!" from email where kind = $1 and sent_at > $2
             and data->>'purpose' is not distinct from $3
           order by sent_at desc offset $4 limit 1"#,
        due.kind,
        (now - A_DAY).to_sqlx(),
        due.data["purpose"].as_str(),
        share - 1,
    )
    .fetch_optional(&app.db)
    .await?;
    Ok(first.map(|at| at.to_jiff() + A_DAY))
}

/// The end of an email's way. A delivery report can be faster than this; then it has written everything already.
/// The link to set a password is not kept.
async fn finish(
    app: &App,
    id: Uuid,
    state: &str,
    sent_at: Option<Timestamp>,
    name_at_resend: Option<String>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "update email set state = $2, sent_at = $3, provider_id = $4, next_try_at = null, data = data - 'link'
         where id = $1 and state = 'waiting'",
        id,
        state,
        sent_at.map(|at| at.to_sqlx()),
        name_at_resend,
    )
    .execute(&app.db)
    .await?;
    Ok(())
}

/// Leaves the email for its next try, at the moment the service asked for if it named one.
async fn wait(app: &App, due: &Due, wish: Option<Timestamp>) -> sqlx::Result<()> {
    let next = wish.unwrap_or(due.next_try_at);
    if next >= due.created_at + GIVE_UP_AFTER {
        tracing::warn!(kind = due.kind, "email given up after 3 days");
        return finish(app, due.id, "not_sent", None, None).await;
    }
    if wish.is_some() {
        sqlx::query!(
            "update email set next_try_at = $2 where id = $1 and state = 'waiting'",
            due.id,
            next.to_sqlx()
        )
        .execute(&app.db)
        .await?;
    }
    Ok(())
}

/// The next try has a key of its own. Only a second try can meet a used key, so the pause is 5 minutes or more. The
/// pauses and the three days go on as they were.
async fn new_key(app: &App, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "update email set data = data || jsonb_build_object('key', tries) where id = $1 and state = 'waiting'",
        id
    )
    .execute(&app.db)
    .await?;
    Ok(())
}

pub enum Answer {
    /// With the name that Resend gave it, which its reports use.
    Taken(Option<String>),
    /// Taken by an earlier try, but it did not arrive.
    Lost(Option<String>),
    /// This email can never be sent.
    Refused,
    /// An earlier try used up the key, with other words. It went out or it failed.
    KeyUsed,
    /// Not now. Perhaps with a pause that the service asked for.
    Later(Option<SignedDuration>),
}

async fn hand_over(app: &App, due: &Due, mail: &Mail) -> Answer {
    let s = &app.settings;
    let Some(real) = &due.to else {
        return Answer::Refused;
    };
    let (to, subject) = match &s.mail_only_to {
        Some(only) => (only, format!("[{real}] {}", mail.subject)),
        // The program does not start like this. If it ever does, nobody gets an email from a test.
        None if s.test_copy => return Answer::Later(None),
        None => (real, mail.subject.clone()),
    };
    // Comes back with each delivery report. "format" is the version of what we send (DATA.md).
    let mut tags = vec![
        json!({"name": "email", "value": due.id}),
        json!({"name": "format", "value": "1"}),
    ];
    if !app.name.is_empty() {
        tags.push(json!({"name": "venue", "value": &*app.name}));
    }
    let mut body = json!({
        "from": from(app, &mail.from),
        "to": [to],
        "subject": subject,
        "html": mail.html,
        "text": mail.text,
        "attachments": mail.files.iter().map(attachment).collect::<Vec<_>>(),
        "tags": tags,
    });
    if let Some(reply_to) = &mail.reply_to {
        body["reply_to"] = json!(reply_to);
    }
    let key = match due.data["key"].as_i64() {
        Some(number) => format!("{}/{number}", due.id),
        None => due.id.to_string(),
    };
    let request = app
        .http
        .post(format!("{}/emails", s.resend_url))
        .timeout(PATIENCE)
        .bearer_auth(&s.resend_api_key)
        .header("idempotency-key", key)
        .json(&body);
    match request.send().await {
        Ok(response) => understood(response).await,
        Err(_) => {
            tracing::warn!(kind = due.kind, "the mail service did not answer");
            Answer::Later(None)
        }
    }
}

/// The first venue writes as MAIL_FROM says. Every other one writes from the same mailbox, the only one that Resend lets us
/// use, under its own name. Only signs that cannot end that name or start an address stay in it. Its owner types that
/// name, and could type the one of another venue, so the address stands behind it: nobody there can change that.
fn from(app: &App, venue: &str) -> String {
    let set = &app.settings.mail_from;
    if app.name.is_empty() {
        return set.clone();
    }
    let mailbox = set.rsplit('<').next().unwrap_or_default();
    let mailbox = mailbox.trim_end_matches('>').trim();
    let fits = |c: &char| c.is_alphanumeric() || " .,'&-".contains(*c);
    let name: String = venue.chars().filter(fits).collect();
    let at = venues::host(&app.settings.public_url);
    format!("\"{}, {at}\" <{mailbox}>", name.trim())
}

fn attachment(file: &File) -> Value {
    let mut value = json!({
        "filename": file.name,
        "content_type": file.mime,
        "content": STANDARD.encode(&file.bytes),
    });
    if let Some(name) = file.shown_as {
        value["content_id"] = json!(name);
    }
    value
}

/// How long a busy service wants to be left alone.
pub fn pause_of(response: &reqwest::Response) -> Option<SignedDuration> {
    let seconds = response.headers().get(header::RETRY_AFTER)?;
    let seconds: i64 = seconds.to_str().ok()?.parse().ok()?;
    Some(SignedDuration::from_secs(seconds.clamp(1, 3600)))
}

/// What an answer of Resend means for the email. Its message can quote the address, so only the code is logged.
async fn understood(response: reqwest::Response) -> Answer {
    let status = response.status();
    let pause = pause_of(&response);
    let body: Value = response.json().await.unwrap_or_default();
    let word = |name: &str| body[name].as_str().unwrap_or_default();
    if status.is_success() {
        return Answer::Taken(body["id"].as_str().map(str::to_owned));
    }
    let code: String = word("name")
        .chars()
        .filter(|c| c.is_ascii_lowercase() || *c == '_')
        .take(40)
        .collect();
    tracing::warn!(
        status = status.as_u16(),
        code,
        "the mail service did not take an email"
    );
    match status {
        StatusCode::CONFLICT if code == "invalid_idempotent_request" => Answer::KeyUsed,
        // Only a bad address ends an email. A wrong key or sender is our own mistake: all emails wait for its repair.
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY
            if word("message").contains("`to`") =>
        {
            Answer::Refused
        }
        StatusCode::TOO_MANY_REQUESTS => Answer::Later(pause),
        _ => Answer::Later(None),
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;

    use super::super::testing::{Fake, Kind, approve, booked, files, letter, minutes, queued};
    use super::*;
    use crate::testkit::Kit;

    async fn state(kit: &Kit, id: Uuid) -> (String, i16) {
        sqlx::query_as("select state, tries from email where id = $1")
            .bind(id)
            .fetch_one(&kit.admin)
            .await
            .expect("email")
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_service_down_for_20_minutes_then_each_email_once(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        fake.set(Kind::Down);
        let mut ids = Vec::new();
        for minute in 0..20 {
            kit.at(&format!("2027-03-02 17:{minute:02}"));
            if minute % 4 == 0 {
                // Bookings go on as if nothing had happened.
                let hour = format!("2027-03-03 {:02}:00", 8 + minute / 2);
                let booking = booked(&kit, "to_check", "Ana Cruz", 2, &[&hour]).await;
                ids.push(queued(&kit, letter("checking", booking)).await);
                approve(&kit, booking).await;
                files(&kit).await;
            }
            send_due(&kit.app).await.expect("job");
        }
        let confirmed = "select count(*) from booking where state = 'confirmed'";
        assert_eq!(kit.count(confirmed).await, 5);
        assert!(fake.asked() > 5, "it kept trying");
        assert!(fake.sent().is_empty());
        fake.set(Kind::Fine);
        minutes(&kit, "2027-03-02 17:20", 0..61).await;
        let sent = fake.sent();
        assert_eq!(sent.len(), 10, "two emails for each of the 5 bookings");
        for id in ids {
            assert_eq!(sent.iter().filter(|m| m.key == id.to_string()).count(), 1);
            assert_eq!(state(&kit, id).await.0, "sent");
        }
        let waiting = "select count(*) from email where state <> 'sent' or next_try_at is not null";
        assert_eq!(kit.count(waiting).await, 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_tries_for_3_days_then_not_sent(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        fake.set(Kind::Down);
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        let mut tries = Vec::new();
        for minute in 0..142 {
            let before = fake.asked();
            minutes(&kit, "2027-03-02 17:00", minute..minute + 1).await;
            tries.extend((fake.asked() > before).then_some(minute));
        }
        assert_eq!(tries, [0, 1, 6, 21, 81, 141]);
        minutes(&kit, "2027-03-02 17:00", 142..4320).await;
        assert_eq!(state(&kit, id).await.0, "not_sent");
        let asked = fake.asked();
        // After a day it is a question first, and from 4 hours later on each try sends without an answer as well.
        assert_eq!(asked, 4 + 71 + 45, "every hour until the third day is over");
        fake.set(Kind::Fine);
        minutes(&kit, "2027-03-05 17:00", 0..120).await;
        assert_eq!(fake.asked(), asked);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_bad_address_ends_at_once_and_a_wrong_key_does_not(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        fake.set(Kind::WrongKey);
        minutes(&kit, "2027-03-02 17:00", 0..1).await;
        assert_eq!(state(&kit, id).await, ("waiting".into(), 1));
        fake.set(Kind::BadAddress);
        minutes(&kit, "2027-03-02 17:01", 0..120).await;
        assert_eq!(state(&kit, id).await, ("not_sent".into(), 2));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_busy_service_is_asked_again_when_it_says(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        fake.set(Kind::Busy);
        for (second, tries) in [("00", 1), ("06", 1), ("07", 2)] {
            kit.at(&format!("2027-03-02 17:00:{second}"));
            send_due(&kit.app).await.expect("job");
            assert_eq!(state(&kit, id).await, ("waiting".into(), tries), "{second}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn data_idempotent_retry_email_after_a_crash_before_recording(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        // Everything up to the answer of the service, and then the power goes.
        let now = kit.app.clock.now();
        let due = claim(&kit.app, now).await.expect("db").expect("due");
        let mut db = kit.app.db.acquire().await.expect("db");
        let mail = letters::write(&kit.app, &mut db, now, &due).await;
        let mail = mail.expect("words").expect("still true");
        let answer = hand_over(&kit.app, &due, &mail).await;
        assert!(matches!(answer, Answer::Taken(Some(_))));
        assert_eq!(state(&kit, id).await, ("waiting".into(), 1));

        minutes(&kit, "2027-03-02 17:00", 0..10).await;
        assert_eq!(fake.asked(), 2);
        assert_eq!(fake.sent().len(), 1, "Ana has one email");
        assert_eq!(state(&kit, id).await, ("sent".into(), 2));

        // The same when only the answer is lost.
        let id = queued(&kit, letter("checking", booking)).await;
        fake.set(Kind::TakesItAndFails);
        minutes(&kit, "2027-03-02 18:00", 0..1).await;
        fake.set(Kind::Fine);
        minutes(&kit, "2027-03-02 18:01", 0..10).await;
        assert_eq!(fake.sent().len(), 2);
        assert_eq!(state(&kit, id).await, ("sent".into(), 2));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn two_copies_of_the_app_send_each_email_once(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        fake.set(Kind::Slow);
        for hour in 10..16 {
            let hour = format!("2027-03-03 {hour}:00");
            let booking = booked(&kit, "to_check", "Ana Cruz", 2, &[&hour]).await;
            queued(&kit, letter("checking", booking)).await;
        }
        let (one, two) = join(send_due(&kit.app), send_due(&kit.app)).await;
        one.and(two).expect("jobs");
        assert_eq!((fake.asked(), fake.sent().len()), (6, 6));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn an_email_waits_for_its_pdf(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        approve(&kit, booking).await;
        minutes(&kit, "2027-03-02 17:00", 0..5).await;
        assert_eq!(fake.asked(), 0);
        files(&kit).await;
        minutes(&kit, "2027-03-02 17:05", 0..1).await;
        let sent = fake.sent();
        let files = sent[0].body["attachments"].as_array().expect("files");
        assert_eq!(files[0]["content_id"], "door-code");
        assert_eq!(files[1]["filename"], "payment-receipt.pdf");
        let paper = sqlx::query_scalar("select id from sales_document");
        let paper = paper.fetch_one(&kit.admin).await.expect("paper");
        let pdf = crate::sales::pdf(&kit.app, paper, false).await;
        assert_eq!(files[1]["content"], STANDARD.encode(pdf.expect("pdf")));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn nfr_28_the_test_copy_writes_only_to_the_owner(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        let settings = std::sync::Arc::make_mut(&mut kit.app.settings);
        settings.test_copy = true;
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        queued(&kit, letter("checking", booking)).await;
        minutes(&kit, "2027-03-02 17:00", 0..1).await;
        assert_eq!(fake.asked(), 0, "no address for tests, no email");
        std::sync::Arc::make_mut(&mut kit.app.settings).mail_only_to =
            Some("carla@example.com".into());
        minutes(&kit, "2027-03-02 17:01", 0..1).await;
        let mail = &fake.sent()[0].body;
        assert_eq!(mail["to"], json!(["carla@example.com"]));
        assert_eq!(
            mail["subject"],
            "[ana@example.com] We are checking your payment"
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_corrected_address_counts_for_waiting_emails(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        sqlx::query("update booking set email = 'ana.cruz@example.com'")
            .execute(&kit.admin)
            .await
            .expect("corrected");
        minutes(&kit, "2027-03-02 17:00", 0..1).await;
        assert_eq!(fake.sent()[0].body["to"], json!(["ana.cruz@example.com"]));
        let to: String = sqlx::query_scalar("select to_address from email where id = $1")
            .bind(id)
            .fetch_one(&kit.admin)
            .await
            .expect("address");
        assert_eq!(to, "ana.cruz@example.com");
    }

    /// The correction comes between taking the email and writing it. The new link must not go to the old address.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_28_a_new_link_never_goes_to_the_old_address(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(&kit, letter("checking", booking)).await;
        let now = kit.app.clock.now();
        let due = claim(&kit.app, now).await.expect("db").expect("due");
        sqlx::query("update booking set email = 'ana.cruz@example.com', link_secret = $1")
            .bind(vec![7_u8; 32])
            .execute(&kit.admin)
            .await
            .expect("corrected");
        let mut db = kit.app.db.acquire().await.expect("db");
        let mail = letters::write(&kit.app, &mut db, now, &due).await;
        assert!(mail.is_err(), "not now");
        minutes(&kit, "2027-03-02 17:01", 0..1).await;
        assert_eq!(state(&kit, id).await, ("sent".into(), 2));
        assert_eq!(fake.sent()[0].body["to"], json!(["ana.cruz@example.com"]));
    }

    /// One email is just leaving and one waits when staff take the address away. Neither goes there any more.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_28_a_removed_address_gets_no_email_that_waited(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let fake = Fake::start(&mut kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(&kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let leaving = queued(&kit, letter("checking", booking)).await;
        let now = kit.app.clock.now();
        let due = claim(&kit.app, now).await.expect("db").expect("due");
        let waiting = queued(&kit, letter("money_back", booking)).await;
        sqlx::query("update booking set email = null, email_key = null")
            .execute(&kit.admin)
            .await
            .expect("removed");
        let mut db = kit.app.db.acquire().await.expect("db");
        let mail = letters::write(&kit.app, &mut db, now, &due).await;
        assert!(mail.is_err(), "not to the old address");
        minutes(&kit, "2027-03-02 17:01", 0..2).await;
        for id in [leaving, waiting] {
            assert_eq!(state(&kit, id).await.0, "not_sent");
        }
        assert_eq!(fake.asked(), 0);
    }
}
