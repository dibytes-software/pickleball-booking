//! The activity log: who did what, when, with the old and the new value. The database numbers and chains the entries
//! and refuses every change.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
