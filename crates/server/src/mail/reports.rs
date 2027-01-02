//! Delivery reports from Resend: did an email arrive (FR-57)?
//!
//! Anybody can call this address, so a report counts only with a fresh signature. Resend signs each delivery of a
//! report anew, with the scheme of Svix: HMAC-SHA256 over "id.timestamp.body".

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sha2::Sha256;
use uuid::Uuid;

use crate::{App, Problem};

/// Older or further ahead than this is refused. The same span that Svix uses in its own libraries.
const FRESH: SignedDuration = SignedDuration::from_mins(5);

/// POST /hooks/resend
pub async fn take(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, Problem> {
    let now = app.clock.now();
    let secret = &app.settings.resend_webhook_secret;
    let id = signed_id(&headers, &body, secret, now)
        .ok_or_else(|| Problem::refused("not_signed", "This report has no valid signature."))?;
    let report: Value = serde_json::from_slice(&body)
        .map_err(|_| Problem::refused("not_json", "This report cannot be read."))?;
    let state = match report["type"].as_str().unwrap_or_default() {
        "email.sent" => "sent",
        "email.delivered" => "delivered",
        "email.bounced" | "email.complained" | "email.failed" | "email.suppressed" => {
            "did_not_arrive"
        }
        _ => return Ok(StatusCode::OK),
    };
    // Resend knows one address for the whole installation. The tag says whose email this was.
    let venue = report["data"]["tags"]["venue"].as_str().unwrap_or_default();
    let app = app.all().iter().find(|a| &*a.name == venue).unwrap_or(&app);
    // Our own id comes back as a tag. It finds the email also when the answer to our request was lost, whichever key
    // that try had. Once we know which try went out, only reports about that one count.
    let ours: Option<Uuid> = report["data"]["tags"]["email"]
        .as_str()
        .and_then(|id| id.parse().ok());
    let theirs = report["data"]["email_id"].as_str();

    let mut tx = app.db.begin().await?;
    let new = sqlx::query!(
        "insert into mail_report (id, at) values ($1, $2) on conflict (id) do nothing",
        id,
        now.to_sqlx()
    )
    .execute(&mut *tx)
    .await?;
    if new.rows_affected() == 1 {
        // "Did not arrive" is the last word, and "sent" is the first: reports can come in any order.
        sqlx::query!(
            "update email set state = $3, next_try_at = null, sent_at = coalesce(sent_at, $4),
               provider_id = coalesce(provider_id, $1), data = data - 'link'
             where (provider_id = $1 or (provider_id is null and id = $2)) and state <> 'did_not_arrive'
               and ($3 <> 'sent' or state in ('waiting', 'not_sent'))",
            theirs,
            ours,
            state,
            now.to_sqlx()
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::OK)
}

/// The id of the report, if signature and age are right.
fn signed_id<'a>(
    headers: &'a HeaderMap,
    body: &[u8],
    secret: &str,
    now: Timestamp,
) -> Option<&'a str> {
    let header = |name: &str| headers.get(name)?.to_str().ok();
    let (id, at, signatures) = (
        header("svix-id")?,
        header("svix-timestamp")?,
        header("svix-signature")?,
    );
    let sent = Timestamp::from_second(at.parse().ok()?).ok()?;
    if now.duration_since(sent).abs() > FRESH {
        return None;
    }
    let key = secret.strip_prefix("whsec_").unwrap_or(secret);
    // Everybody knows the empty key. It would come from a secret that was pasted in part.
    let key = STANDARD.decode(key).ok().filter(|key| !key.is_empty())?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).ok()?;
    for part in [id.as_bytes(), b".", at.as_bytes(), b".", body] {
        mac.update(part);
    }
    // While the secret is being replaced there are two signatures. `verify_slice` takes the same time for all.
    let right = signatures
        .split(' ')
        .filter_map(|s| STANDARD.decode(s.strip_prefix("v1,")?).ok())
        .any(|signature| mac.clone().verify_slice(&signature).is_ok());
    right.then_some(id)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::json;

    use super::super::send::send_due;
    use super::super::testing::{Fake, Kind, booked, letter, minutes, queued};
    use super::*;
    use crate::testkit::Kit;
    use crate::venues::tests::{Two, twins};

    struct Report {
        id: &'static str,
        at: Timestamp,
        body: String,
        signature: String,
    }

    fn report(kit: &Kit, id: &'static str, kind: &str, email_id: &str, tags: Value) -> Report {
        let at = kit.app.clock.now();
        let data = json!({"email_id": email_id, "to": ["ana@example.com"], "tags": tags});
        let body = json!({"type": kind, "created_at": at, "data": data}).to_string();
        let key = STANDARD
            .decode("bWFkZS11cC1mb3ItdGVzdHM=")
            .expect("secret of the test kit");
        let signature = signed(&key, &format!("{id}.{}.{body}", at.as_second()));
        Report {
            id,
            at,
            body,
            signature,
        }
    }

    fn signed(key: &[u8], text: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("key");
        mac.update(text.as_bytes());
        format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn threat_false_delivery_report_signed_with_an_empty_key() {
        let now = crate::testkit::manila("2027-03-02 17:00");
        let at = now.as_second().to_string();
        for (secret, key, counts) in [
            ("whsec_", "", false),
            ("whsec_not base64", "", false),
            ("whsec_a2V5", "key", true),
        ] {
            let signature = signed(key.as_bytes(), &format!("msg_1.{at}.{{}}"));
            let mut headers = HeaderMap::new();
            for (name, value) in [
                ("svix-id", "msg_1"),
                ("svix-timestamp", &at),
                ("svix-signature", &signature),
            ] {
                headers.insert(name, value.parse().expect("value"));
            }
            let id = signed_id(&headers, b"{}", secret, now);
            assert_eq!(id.is_some(), counts, "{secret}");
        }
    }

    async fn deliver(kit: &Kit, report: &Report) -> StatusCode {
        let request = Request::post("/hooks/resend")
            .header("svix-id", report.id)
            .header("svix-timestamp", report.at.as_second())
            .header("svix-signature", &report.signature)
            .body(Body::from(report.body.clone()));
        kit.raw(request.expect("request")).await.0
    }

    /// One email that went out, with its id and the name Resend gave it.
    async fn sent(kit: &mut Kit) -> (Uuid, String) {
        let fake = Fake::start(kit).await;
        kit.at("2027-03-02 17:00");
        let booking = booked(kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(kit, letter("checking", booking)).await;
        send_due(&kit.app).await.expect("job");
        (id, fake.sent()[0].id.clone())
    }

    /// Resend has one mailbox and one address for reports. Players see the venue's name, and the report finds its way.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_63_emails_come_from_their_venue_and_reports_go_back_to_it(db: sqlx::PgPool) {
        let (first, mut second) = twins(db).await;
        sqlx::query("update venue set trade_name = $1, email = 'desk@second.example'")
            .bind("North\" <x@y.example>, & Co. ñ")
            .execute(&second.admin)
            .await
            .expect("a name");
        let fake = Fake::start(&mut second).await;
        for kit in [&first, &second] {
            kit.at("2027-03-02 17:00");
            let booking = booked(kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
            queued(kit, letter("checking", booking)).await;
        }
        let two = Two::of(first, second);
        send_due(&two.second.app).await.expect("job");
        let sent = fake.sent();
        assert_eq!(sent.len(), 1, "only its own email");
        let body = &sent[0].body;
        // Its owner may call it like another venue. The address behind the name cannot be chosen.
        let at = crate::venues::host(&two.second.app.settings.public_url);
        let from = format!("\"North xy.example, & Co. ñ, {at}\" <courts@example.com>");
        assert_eq!(body["from"], from);
        assert_eq!(body["reply_to"], "desk@second.example");
        let its = json!({"name": "venue", "value": &*two.second.app.name});
        let tags = body["tags"].as_array().expect("tags");
        assert!(tags.contains(&its), "{tags:?}");
        let text = body["html"].as_str().expect("html");
        assert!(
            text.contains(&two.second.app.settings.public_url),
            "its own links"
        );
        assert!(!text.contains(&two.first.app.settings.public_url));

        // Resend calls the address of the first venue.
        let tags = json!({"venue": &*two.second.app.name});
        let bounced = report(&two.first, "msg_1", "email.bounced", &sent[0].id, tags);
        assert_eq!(deliver(&two.first, &bounced).await, StatusCode::OK);
        let states = (state(&two.first).await, state(&two.second).await);
        assert_eq!(states, ("waiting".into(), "did_not_arrive".into()));
    }

    async fn state(kit: &Kit) -> String {
        sqlx::query_scalar("select state from email")
            .fetch_one(&kit.admin)
            .await
            .expect("state")
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn threat_false_delivery_report_refused(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (_, name) = sent(&mut kit).await;
        let good = || report(&kit, "msg_1", "email.delivered", &name, json!({}));
        let tampered = |change: fn(&mut Report)| {
            let mut report = good();
            change(&mut report);
            report
        };
        let false_ones = [
            ("unsigned", tampered(|r| r.signature = String::new())),
            (
                "other version",
                tampered(|r| r.signature = r.signature.replace("v1,", "v2,")),
            ),
            ("half a signature", tampered(|r| r.signature.truncate(20))),
            (
                "changed text",
                tampered(|r| r.body = r.body.replace("delivered", "bounced")),
            ),
            ("changed id", tampered(|r| r.id = "msg_2")),
            (
                "changed time",
                tampered(|r| r.at += SignedDuration::from_secs(1)),
            ),
        ];
        for (what, report) in &false_ones {
            assert_eq!(
                deliver(&kit, report).await,
                StatusCode::BAD_REQUEST,
                "{what}"
            );
        }
        let bare = Request::post("/hooks/resend").body(Body::from(good().body));
        let (status, _) = kit.raw(bare.expect("request")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "no headers at all");

        // Signed well, but 5 minutes and 1 second old, or from the future.
        let old = good();
        for moment in ["2027-03-02 17:05:01", "2027-03-02 16:54:59"] {
            kit.at(moment);
            assert_eq!(
                deliver(&kit, &old).await,
                StatusCode::BAD_REQUEST,
                "{moment}"
            );
        }
        assert_eq!(state(&kit).await, "sent");
        assert_eq!(kit.count("select count(*) from mail_report").await, 0);
        kit.at("2027-03-02 17:05:00");
        assert_eq!(deliver(&kit, &old).await, StatusCode::OK);
        assert_eq!(state(&kit).await, "delivered");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn threat_false_delivery_report_repeated_has_one_effect(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (_, name) = sent(&mut kit).await;
        let delivered = report(&kit, "msg_1", "email.delivered", &name, json!({}));
        assert_eq!(deliver(&kit, &delivered).await, StatusCode::OK);
        // If the second one counted, it would bring the state back.
        sqlx::query("update email set state = 'sent'")
            .execute(&kit.admin)
            .await
            .expect("state");
        assert_eq!(deliver(&kit, &delivered).await, StatusCode::OK);
        assert_eq!(state(&kit).await, "sent");
        assert_eq!(kit.count("select count(*) from mail_report").await, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_shows_what_became_of_an_email(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (_, name) = sent(&mut kit).await;
        for (id, kind, then) in [
            ("msg_1", "email.opened", "sent"),
            ("msg_2", "email.delivered", "delivered"),
            ("msg_3", "email.complained", "did_not_arrive"),
            ("msg_4", "email.delivered", "did_not_arrive"),
        ] {
            let report = report(&kit, id, kind, &name, json!({}));
            assert_eq!(deliver(&kit, &report).await, StatusCode::OK);
            assert_eq!(state(&kit).await, then, "after {kind}");
        }
        let unknown = report(&kit, "msg_5", "email.bounced", "nobody", json!([]));
        assert_eq!(deliver(&kit, &unknown).await, StatusCode::OK);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_report_can_be_faster_than_our_own_note(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (id, name) = sent(&mut kit).await;
        // As after a crash between sending and recording.
        sqlx::query(
            "update email set state = 'waiting', next_try_at = created_at, sent_at = null, provider_id = null",
        )
        .execute(&kit.admin)
        .await
        .expect("state");
        let bounced = report(&kit, "msg_1", "email.bounced", &name, json!({"email": id}));
        assert_eq!(deliver(&kit, &bounced).await, StatusCode::OK);
        assert_eq!(state(&kit).await, "did_not_arrive");
        send_due(&kit.app).await.expect("job");
        assert_eq!(state(&kit).await, "did_not_arrive");
    }

    const START: &str = "2027-03-02 17:00";

    /// The first try of an email fails like this at 5 PM. Then its words change, and the second try meets a used key.
    async fn used_key(kit: &mut Kit, first: Kind) -> (Fake, Uuid) {
        let fake = Fake::start(kit).await;
        kit.at(START);
        let booking = booked(kit, "to_check", "Ana Cruz", 2, &["2027-03-03 19:00"]).await;
        let id = queued(kit, letter("checking", booking)).await;
        fake.set(first);
        minutes(kit, START, 0..1).await;
        fake.set(Kind::Fine);
        sqlx::query("update venue set phone = '0917 000 0009'")
            .execute(&kit.admin)
            .await
            .expect("other words");
        minutes(kit, START, 1..6).await;
        assert_eq!(fake.asked(), 2, "5 minutes for the report");
        assert_eq!(state(kit).await, "waiting");
        (fake, id)
    }

    fn new_words(fake: &Fake) -> Vec<bool> {
        let texts = fake.sent().into_iter().map(|m| m.body["text"].to_string());
        texts.map(|text| text.contains("0917 000 0009")).collect()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_a_failed_try_that_used_up_its_key_does_not_stop_the_email(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, _) = used_key(&mut kit, Kind::OnlyNotesTheKey).await;
        minutes(&kit, START, 6..120).await;
        assert_eq!(new_words(&fake), [true], "once, with the new words");
        assert_eq!((fake.asked(), state(&kit).await), (4, "sent".into()));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_a_new_key_does_not_start_the_pauses_or_the_three_days_again(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, _) = used_key(&mut kit, Kind::OnlyNotesTheKey).await;
        fake.set(Kind::Down);
        let mut tries = Vec::new();
        for minute in 6..142 {
            let before = fake.asked();
            minutes(&kit, START, minute..minute + 1).await;
            tries.extend((fake.asked() > before).then_some(minute));
        }
        assert_eq!(tries, [6, 21, 81, 141]);
        minutes(&kit, START, 142..4320).await;
        assert_eq!(state(&kit).await, "not_sent");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_a_report_in_time_prevents_a_second_email(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, id) = used_key(&mut kit, Kind::TakesItAndFails).await;
        let name = fake.sent()[0].id.clone();
        let says = |msg: &'static str, kind| report(&kit, msg, kind, &name, json!({"email": id}));
        assert_eq!(
            deliver(&kit, &says("msg_1", "email.sent")).await,
            StatusCode::OK
        );
        assert_eq!(state(&kit).await, "sent");
        minutes(&kit, START, 6..120).await;
        assert_eq!((fake.asked(), new_words(&fake)), (2, vec![false]));
        for (msg, kind) in [("msg_2", "email.delivered"), ("msg_3", "email.sent")] {
            assert_eq!(deliver(&kit, &says(msg, kind)).await, StatusCode::OK);
            assert_eq!(state(&kit).await, "delivered", "after {kind}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_without_answer_and_report_we_ask_before_sending_new_words(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, _) = used_key(&mut kit, Kind::TakesItAndFails).await;
        minutes(&kit, START, 6..120).await;
        assert_eq!(new_words(&fake), [false], "she has it already");
        assert_eq!(state(&kit).await, "sent");
    }

    /// The key may not read, so nobody can tell that the first one went out.
    #[sqlx::test(migrations = "../../migrations")]
    async fn fr_57_accepted_rest_two_emails_when_answer_and_report_are_lost(db: sqlx::PgPool) {
        let mut kit = Kit::venue(db).await;
        let (fake, id) = used_key(&mut kit, Kind::TakesItAndFails).await;
        fake.set(Kind::MayOnlySend);
        minutes(&kit, START, 6..120).await;
        assert_eq!(new_words(&fake), [false, true]);
        assert_eq!(state(&kit).await, "sent");
        // The report about the first one comes too late and changes nothing. The one about the second counts.
        let sent = fake.sent();
        for (msg, mail, kind, then) in [
            ("msg_1", &sent[0], "email.bounced", "sent"),
            ("msg_2", &sent[1], "email.delivered", "delivered"),
        ] {
            let report = report(&kit, msg, kind, &mail.id, json!({"email": id}));
            assert_eq!(deliver(&kit, &report).await, StatusCode::OK);
            assert_eq!(state(&kit).await, then, "after {msg}");
        }
    }
}
