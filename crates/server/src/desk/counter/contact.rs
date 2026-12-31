//! Correcting who the player is and how to reach them, and sending the last email again.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use rules::input;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{Change, not_possible};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::error::{At, Sent, check, optional};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem, auth, bookings};

/// `ContactRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct ContactRequest {
    #[serde(default)]
    name: String,
    email: Option<String>,
    mobile: Option<String>,
}

/// POST /api/staff/bookings/{code}/contact. Papers that are out keep the name they were made for.
pub async fn correct(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(form): Sent<ContactRequest>,
) -> Result<Json<Value>, Problem> {
    let mut wrong = BTreeMap::new();
    let name = check(&mut wrong, "name", input::name(&form.name));
    let email = optional(&mut wrong, "email", form.email.as_deref(), input::email);
    let mobile = optional(&mut wrong, "mobile", form.mobile.as_deref(), input::mobile);
    let (Some(name), true) = (name, wrong.is_empty()) else {
        return Err(Problem::fields(wrong));
    };
    let mut change = match Change::begin(&app, once, &code, &form).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let id = change.line.id;
    let before = sqlx::query!(
        r#"select name, email, email_key, mobile,
             exists (select from email e where e.booking_id = b.id and e.staff_id is null) as "mailed!"
           from booking b where id = $1"#,
        id
    )
    .fetch_one(&mut *change.tx)
    .await?;
    // Also when it is only taken away: whoever reads the mail there must not keep the link. But before the first email
    // only the player has it, perhaps while paying.
    let moved = before.email_key.as_ref() != email.as_ref().map(|email| &email.key)
        && (email.is_some() || before.mailed);
    sqlx::query!(
        "update booking set name = $2, email = $3, email_key = $4, mobile = $5, mobile_key = $6 where id = $1",
        id,
        name,
        email.as_ref().map(|email| email.value.as_str()),
        email.as_ref().map(|email| email.key.as_str()),
        mobile.as_ref().map(|mobile| mobile.value.as_str()),
        mobile.as_ref().map(|mobile| mobile.key.as_str())
    )
    .execute(&mut *change.tx)
    .await?;
    let (mut old, mut new, mut changed) = (Map::new(), Map::new(), Vec::new());
    if moved {
        new_link(&mut change, email.as_ref().map(|email| &*email.value)).await?;
        new.insert("new_private_link".to_owned(), json!(true));
    }
    // The log shortens emails and numbers, and then an old and a new one can look the same. So it names what changed.
    let (email, mobile) = (email.map(|e| e.value), mobile.map(|m| m.value));
    let all = [
        ("name", json!(before.name), json!(name)),
        ("email", json!(before.email), json!(email)),
        ("mobile", json!(before.mobile), json!(mobile)),
    ];
    for (field, was, is) in all.into_iter().filter(|(_, was, is)| was != is) {
        old.insert(field.to_owned(), was);
        new.insert(field.to_owned(), is);
        changed.push(field);
    }
    new.insert("corrected".to_owned(), json!(changed));
    let entry = Entry {
        by: By::Staff(&me),
        action: "contact.corrected",
        booking: Some(id),
        old: Some(old.into()),
        new: Some(new.into()),
        reason: None,
    };
    change.finish(&me, entry).await
}

/// Whoever reads the mail at the old address has the private link and perhaps the QR code. Both stop working now, and
/// the new ones go to the new address at once, if there is one, whether or not somebody sends the last email again.
async fn new_link(change: &mut Change, to: Option<&str>) -> sqlx::Result<()> {
    let id = change.line.id;
    let secret = auth::new_secret();
    // The link is gone 6 months after play, and then there is no old one to remember.
    sqlx::query!(
        "update booking set old_links = array_remove(old_links || link_secret, null), link_secret = $2 where id = $1",
        id,
        &secret[..]
    )
    .execute(&mut *change.tx)
    .await?;
    if change.line.state == "confirmed" {
        bookings::new_door_code(&mut change.tx, change.now, id).await?;
        // The invoice or payment receipt has reached nobody yet. Its email has the new link too.
        let unsent = sqlx::query_scalar!(
            "select s.id from sales_document s where s.booking_id = $1 and s.kind <> 'credit_memo'
               and not exists (select from email e where e.booking_id = $1 and e.kind = 'yours' and e.state <> 'not_sent')
             order by s.issued_at desc, s.id desc limit 1",
            id
        )
        .fetch_optional(&mut *change.tx)
        .await?;
        if let Some(paper) = unsent {
            return bookings::mail_paper(&mut change.tx, change.now, id, paper).await;
        }
    }
    let Some(to) = to else { return Ok(()) };
    let letter = Letter {
        kind: "new_link",
        to,
        booking: Some(id),
        ..Default::default()
    };
    mail::queue(&mut change.tx, change.now, letter).await
}

/// POST /api/staff/bookings/{code}/send-again. The last email once more, to the address the booking has now. But when
/// the invoice or payment receipt of a confirmed booking has not gone to that address yet, it goes first. The email with
/// a new link counts only when there is no other.
pub async fn send_again(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let id = change.line.id;
    let b = sqlx::query!(
        r#"select b.email, b.state, d.id as "paper?",
             e.kind as "kind?", e.document_id as "document_id?", e.data as "data?",
             exists (select from email m where m.booking_id = b.id and m.document_id = d.id and m.to_address = b.email
                       and m.state not in ('not_sent', 'did_not_arrive')) as "has_paper!"
           from booking b left join lateral (
             select s.id from sales_document s where s.booking_id = b.id and s.kind <> 'credit_memo'
             order by s.issued_at desc, s.id desc limit 1) d on true
           left join lateral (
             select m.kind, m.document_id, m.data from email m where m.booking_id = b.id and m.staff_id is null
             order by m.kind = 'new_link', m.created_at desc, m.id desc limit 1) e on true
           where b.id = $1"#,
        id
    )
    .fetch_one(&mut *change.tx)
    .await?;
    let Some(to) = b.email else {
        return Err(not_possible("This booking has no email address."));
    };
    let last = b.kind.as_deref().and_then(kind);
    let paper_first = last == Some("yours") || (b.state == "confirmed" && !b.has_paper);
    let kind = if let Some(paper) = b.paper.filter(|_| paper_first) {
        bookings::mail_paper(&mut change.tx, change.now, id, paper).await?;
        "yours"
    } else {
        let Some((kind, mut data)) = last.zip(b.data) else {
            return Err(not_possible("No email went out for this booking yet."));
        };
        // A paper in it says REPRINT.
        data["reprint"] = json!(true);
        let letter = Letter {
            kind,
            to: &to,
            booking: Some(id),
            document: b.document_id,
            data,
            ..Default::default()
        };
        mail::queue(&mut change.tx, change.now, letter).await?;
        kind
    };
    let entry = Entry {
        by: By::Staff(&me),
        action: "email.sent_again",
        booking: Some(id),
        old: None,
        new: Some(json!({"kind": kind, "email": to})),
        reason: None,
    };
    change.finish(&me, entry).await
}

/// The emails that belong to a booking.
fn kind(word: &str) -> Option<&'static str> {
    let all = [
        "checking",
        "yours",
        "not_accepted",
        "closed_court",
        "new_time",
        "money_back",
        "new_link",
    ];
    all.into_iter().find(|kind| *kind == word)
}
