//! The activity log: who did what, when, with the old and the new value. The database numbers and chains the entries
//! and refuses every change.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::{DiscountKind, PaymentMethod, words};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::auth::Me;

pub enum By<'a> {
    Staff(&'a Me),
    Player,
    System,
}

pub struct Entry<'a> {
    pub by: By<'a>,
    /// Such as "payment.approved" or "price.changed": thing, dot, what happened.
    pub action: &'static str,
    pub booking: Option<Uuid>,
    pub old: Option<Value>,
    pub new: Option<Value>,
    pub reason: Option<&'a str>,
}

/// Call this last in a transaction: writers of the log wait for each other until the commit.
pub async fn write(db: &mut PgConnection, now: Timestamp, entry: Entry<'_>) -> sqlx::Result<()> {
    let (staff, who) = match entry.by {
        By::Staff(me) => (Some(me.id), me.name.as_str()),
        By::Player => (None, "player"),
        By::System => (None, "system"),
    };
    // The database fills in id and chain.
    sqlx::query!(
        "insert into activity_log (id, chain, at, staff_id, who, action, booking_id, old_value, new_value, reason)
         values (0, '', $1, $2, $3, $4, $5, $6, $7, $8)",
        now.to_sqlx(),
        staff,
        who,
        entry.action,
        entry.booking,
        entry.old.map(shortened),
        entry.new.map(shortened),
        entry.reason,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Emails and mobile numbers under these names never enter the log in full, so a person can still be forgotten.
fn shortened(value: Value) -> Value {
    match value {
        Value::Object(map) => map
            .into_iter()
            .map(|(name, v)| {
                let v = match (name.as_str(), v) {
                    ("email", Value::String(s)) => Value::String(short_email(&s)),
                    ("mobile", Value::String(s)) => Value::String(short_mobile(&s)),
                    (_, v) => shortened(v),
                };
                (name, v)
            })
            .collect(),
        Value::Array(list) => list.into_iter().map(shortened).collect(),
        other => other,
    }
}

/// "ana.cruz@example.com" becomes "a…@example.com".
pub fn short_email(email: &str) -> String {
    let (name, host) = email.split_once('@').unwrap_or((email, ""));
    format!("{}…@{host}", name.chars().take(1).collect::<String>())
}

/// "0917 123 4567" becomes "…567".
pub fn short_mobile(mobile: &str) -> String {
    let digits: Vec<char> = mobile.chars().filter(char::is_ascii_digit).collect();
    format!(
        "…{}",
        digits[digits.len().saturating_sub(3)..]
            .iter()
            .collect::<String>()
    )
}

/// `LogLine` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct LogLine {
    pub id: i64,
    pub at: Timestamp,
    pub who: String,
    pub action: String,
    /// From the function `sentence`.
    pub sentence: String,
    pub code: Option<String>,
    pub old_value: Option<Value>,
    pub new_value: Option<Value>,
    pub reason: Option<String>,
}

/// What happened to one booking, newest first.
pub async fn history(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Vec<LogLine>> {
    let rows = sqlx::query!(
        "select l.id, l.at, l.who, l.action, b.code, l.old_value, l.new_value, l.reason
         from activity_log l join booking b on b.id = l.booking_id where l.booking_id = $1 order by l.id desc",
        booking
    )
    .fetch_all(db)
    .await?;
    let line = rows.into_iter().map(|r| LogLine {
        id: r.id,
        at: r.at.to_jiff(),
        who: r.who,
        sentence: sentence(&r.action, r.old_value.as_ref(), r.new_value.as_ref()),
        action: r.action,
        code: Some(r.code),
        old_value: r.old_value,
        new_value: r.new_value,
        reason: r.reason,
    });
    Ok(line.collect())
}

/// Only actions whose name alone reads badly. "payment.approved" is "Payment approved" without a line here.
const IN_WORDS: &[(&str, &str)] = &[
    ("walk_in.entered", "Walk-in entered"),
    ("check_in.done", "Checked in"),
    ("check_in.undone", "Check-in undone"),
    ("check_in.no_card", "No card at the door"),
    ("venues.added", "Venue added"),
    ("venues.invited", "New link for the owner of a venue"),
    ("missed.noted", "Marked \"Did not come\""),
    ("missed.undone", "\"Did not come\" undone"),
];

/// An entry of the log in plain words: "Booking moved: court from Court 1 to Court 2". It says what the entry
/// holds, so give old and new values readable names, and words instead of ids.
pub fn sentence(action: &str, old: Option<&Value>, new: Option<&Value>) -> String {
    let what = match IN_WORDS.iter().find(|(name, _)| *name == action) {
        Some((_, words)) => (*words).to_owned(),
        None => capital(&label(&action.replace('.', " "))),
    };
    let (old, mut new) = (with_hours(old), with_hours(new));
    // Its sentence stands beside this one, as the reason of the entry. Of "other", the note is that sentence.
    if new.remove("reject_reason") == Some("other".into()) {
        new.remove("note");
    }
    let changed = new.iter().filter_map(|(name, now)| match old.get(name) {
        Some(before) if before == now => None,
        Some(_) if now.is_boolean() => Some(named(name, now)),
        Some(before) => {
            let name = if name == "state" {
                "booking"
            } else {
                name.as_str()
            };
            Some(format!(
                "{} from {} to {}",
                label(name),
                said(before),
                said(now)
            ))
        }
        None if now.is_null() => None,
        None => Some(named(name, now)),
    });
    let gone = old
        .iter()
        .filter(|(name, before)| !before.is_null() && !new.contains_key(*name))
        .map(|(name, before)| format!("{} was {}", label(name), said(before)));
    // "Staff switched off" has said it already.
    let details = listed(changed.chain(gone).filter(|detail| !what.ends_with(detail)));
    if details.is_empty() {
        what
    } else {
        format!("{what}: {details}")
    }
}

/// What has no words is left out.
fn listed(details: impl Iterator<Item = String>) -> String {
    let details = details.map(|detail| detail.trim().to_owned());
    let said: Vec<_> = details.filter(|detail| !detail.is_empty()).collect();
    said.join(", ")
}

/// What an entry holds. The start and the end of a block become hours, as a booking has them.
fn with_hours(value: Option<&Value>) -> serde_json::Map<String, Value> {
    let mut entry = value
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let at = |name: &str| entry.get(name)?.as_str()?.parse::<Timestamp>().ok();
    let block = at("starts").zip(at("ends"));
    if let Some((starts, ends)) = block {
        let first = rules::day_of(starts);
        let hours = if rules::day_of(ends - SignedDuration::from_secs(1)) == first {
            format!("{}, {}", words::day(first), words::from_to(starts, ends))
        } else {
            format!("{} to {}", words::day_hour(starts), words::day_hour(ends))
        };
        entry.retain(|name, _| name != "starts" && name != "ends");
        entry.insert("hours".to_owned(), hours.into());
    }
    entry
}

fn capital(text: &str) -> String {
    let mut signs = text.chars();
    let first = signs.next().map(|sign| sign.to_ascii_uppercase());
    first.into_iter().chain(signs).collect()
}

/// A state, and what a link was for, say enough without their names: "payment to check", "invitation".
fn label(name: &str) -> String {
    match name {
        "state" | "link" => String::new(),
        _ => name.replace('_', " "),
    }
}

/// Name, yes and no. Everything else is its own name when it is yes, and left out when it is no: give it a line here
/// if the no is what people have to know.
const YES_NO: &[(&str, &str, &str)] = &[
    ("active", "switched on", "switched off"),
    ("did_not_come", "did not come", "\"Did not come\" undone"),
    ("has_court", "", "no court"),
    ("open", "", ""),
];

fn yes_or_no(name: &str, yes: bool) -> String {
    match YES_NO.iter().find(|(known, ..)| *known == name) {
        Some((_, words, _)) if yes => (*words).to_owned(),
        Some((.., words)) => (*words).to_owned(),
        None if yes => label(name),
        None => String::new(),
    }
}

/// "method GCash". But "Court 2" and not "court Court 2".
fn named(name: &str, value: &Value) -> String {
    if let Value::Bool(yes) = value {
        return yes_or_no(name, *yes);
    }
    let (label, said) = (label(name), said(value));
    let again = format!("{} ", label.trim_end_matches('s'));
    if said.to_lowercase().starts_with(&again) {
        said
    } else {
        format!("{label} {said}")
    }
}

/// A value as people say it: hours, moments, days and pesos as everywhere else in the app.
fn said(value: &Value) -> String {
    match value {
        Value::Null => "nothing".to_owned(),
        Value::Bool(true) => "yes".to_owned(),
        Value::Bool(false) => "no".to_owned(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => said_text(text),
        Value::Array(list) => {
            let hours = list.iter().map(|v| v.as_str()?.parse().ok());
            match hours.collect::<Option<Vec<Timestamp>>>() {
                Some(starts) if !starts.is_empty() => words::day_hours(&starts),
                _ => list.iter().map(said).collect::<Vec<_>>().join(", "),
            }
        }
        Value::Object(map) => listed(map.iter().map(|(name, v)| named(name, v))),
    }
}

fn said_text(text: &str) -> String {
    if let Ok(at) = text.parse::<Timestamp>() {
        return format!("{}, {}", words::day(rules::day_of(at)), words::time(at));
    }
    // With dashes only, because a reference number can look like 20270303.
    if text.len() == 10
        && text.contains('-')
        && let Ok(day) = text.parse()
    {
        return words::day_with_year(day);
    }
    let centavos = text.split_once('.').map(|(_, places)| places.len());
    if centavos == Some(2)
        && let Ok(amount) = text.parse()
    {
        return words::pesos(amount);
    }
    if text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        return stored_word(text);
    }
    text.to_owned()
}

/// Only words of the tables that read badly in a sentence. "wrong_amount" is "wrong amount" without a line here.
const STORED: &[(&str, &str)] = &[
    ("to_check", "payment to check"),
    ("no_money", "no money arrived"),
    ("checking", "payment being checked"),
    ("yours", "booking confirmed"),
    ("invite", "invitation"),
    ("reset", "forgotten password"),
];

/// Ways to pay and kinds of discount are called the same everywhere.
fn stored_word(word: &str) -> String {
    let method = word.parse().ok().map(PaymentMethod::label);
    let discount = word.parse().ok().map(DiscountKind::label);
    let other = STORED.iter().find(|(stored, _)| *stored == word);
    let name = method.or(discount).or(other.map(|(_, words)| *words));
    name.map_or_else(|| label(word), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_entry_reads_as_a_sentence() {
        let old = json!({"court": "Court 1", "hours": ["2027-03-03T07:00:00Z"]});
        let new = json!({"court": "Court 1", "hours": ["2027-03-06T11:00:00Z"]});
        assert_eq!(
            sentence("booking.moved", Some(&old), Some(&new)),
            "Booking moved: hours from Wed 3 Mar, 3 to 4 PM to Sat 6 Mar, 7 to 8 PM"
        );
        let new = json!({"amount": "1200.00", "method": "cash", "paper_date": "2027-03-03",
            "reference_number": "20270303"});
        assert_eq!(
            sentence("payment.approved", None, Some(&new)),
            "Payment approved: amount ₱1,200.00, method Cash, paper date Wed 3 Mar 2027, reference number 20270303"
        );
        for (stored, words) in [
            (json!({"method": "gcash"}), "method GCash"),
            (json!({"method": "maya"}), "method Maya"),
            (json!({"discount": "pwd"}), "discount PWD"),
            (json!({"discount": "valor"}), "discount Medal of Valor"),
            (json!({"state": "to_check"}), "payment to check"),
            (
                json!({"amount": "400.00", "used_before": false}),
                "amount ₱400.00",
            ),
            (json!({"used_before": true}), "used before"),
            (json!({"has_court": true, "method": "maya"}), "method Maya"),
            (json!({"has_court": false}), "no court"),
            (json!({"active": true}), "switched on"),
            (json!({"active": false}), "switched off"),
            (
                json!({"starts": "2027-03-05T13:00:00Z", "ends": "2027-03-05T16:00:00Z"}),
                "hours Fri 5 Mar, 9 PM to midnight",
            ),
            (
                json!({"starts": "2027-03-05T13:00:00Z", "ends": "2027-03-07T02:00:00Z"}),
                "hours Fri 5 Mar, 9 PM to Sun 7 Mar, 10 AM",
            ),
            (json!({"why": "wrong_amount"}), "why wrong amount"),
            (json!({"why": "slot_gone"}), "why slot gone"),
            (json!({"court": "Court 2"}), "Court 2"),
            (json!({"court": "Garden"}), "court Garden"),
            (
                json!({"courts": ["Court 1", "Court 2"]}),
                "Court 1, Court 2",
            ),
        ] {
            let said = sentence("test.done", None, Some(&stored));
            assert_eq!(said, format!("Test done: {words}"));
        }
        assert_eq!(sentence("check_in.undone", None, None), "Check-in undone");
        let new = json!({"invoice": 42, "paper_number": null});
        assert_eq!(
            sentence("walk_in.entered", None, Some(&new)),
            "Walk-in entered: invoice 42"
        );
        assert_eq!(
            sentence("hold.ended", Some(&json!({"state": "held"})), None),
            "Hold ended: was held"
        );
        for (action, old, new, words) in [
            (
                "payment.taken_back",
                json!({"state": "rejected"}),
                json!({"state": "to_check"}),
                "Payment taken back: booking from rejected to payment to check",
            ),
            (
                "payment.rejected",
                json!({}),
                json!({"amount_arrived": "0.00", "reject_reason": "no_money", "note": "Ana calls back"}),
                "Payment rejected: amount arrived ₱0.00, note Ana calls back",
            ),
            (
                "payment.rejected",
                json!({}),
                json!({"amount_arrived": "0.00", "reject_reason": "other", "note": "The picture is dark"}),
                "Payment rejected: amount arrived ₱0.00",
            ),
            (
                "staff.password_set",
                json!({}),
                json!({"link": "invite"}),
                "Staff password set: invitation",
            ),
            (
                "block.changed",
                json!({"starts": "2027-03-05T10:00:00Z", "ends": "2027-03-05T13:00:00Z"}),
                json!({"starts": "2027-03-05T10:00:00Z", "ends": "2027-03-05T12:00:00Z"}),
                "Block changed: hours from Fri 5 Mar, 6 to 9 PM to Fri 5 Mar, 6 to 8 PM",
            ),
            (
                "account.changed",
                json!({"active": true}),
                json!({"active": false, "account": "GCash"}),
                "Account changed: account GCash, switched off",
            ),
            (
                "staff.switched_off",
                json!({"active": true}),
                json!({"active": false, "person": "Ben"}),
                "Staff switched off: person Ben",
            ),
            (
                "booking.opened",
                json!({"open": false}),
                json!({"open": true}),
                "Booking opened",
            ),
        ] {
            assert_eq!(sentence(action, Some(&old), Some(&new)), words);
        }
    }

    #[test]
    fn contact_details_enter_the_log_shortened() {
        let v = shortened(
            json!({"name": "Ana", "email": "ana@example.com", "old": [{"mobile": "+63 917 123 4567"}]}),
        );
        assert_eq!(
            v,
            json!({"name": "Ana", "email": "a…@example.com", "old": [{"mobile": "…567"}]})
        );
    }
}
