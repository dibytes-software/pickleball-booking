//! Emails. A change queues them in its own transaction; the worker writes the words, sends and tries again.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::routes::Routes;

/// One email that a change causes. The words are written when it is sent, from the booking as it stands then.
#[derive(Default)]
pub struct Letter<'a> {
    /// One of the kinds in table `email`, which are the rows of "Emails the app sends".
    pub kind: &'static str,
    pub to: &'a str,
    pub booking: Option<Uuid>,
    pub staff: Option<i32>,
    /// Goes along as a PDF.
    pub document: Option<Uuid>,
    /// What the words need beyond the booking:
    /// checking: {"why": "sent" | "slot_gone" | "reversed" | "taken_back"}; not_accepted: {"reason", "note"};
    /// closed_court: {"reason", "hours": [the starts that were lost]}; money_back: {"amount", "reference_number", "method"};
    /// set_password: {"purpose", "link"}; account_changed: {"what"}; yours: {"reprint": true} when it is sent again.
    pub data: Value,
    /// At most one email with this key, ever.
    pub once: Option<String>,
}

pub async fn queue(db: &mut PgConnection, now: Timestamp, letter: Letter<'_>) -> sqlx::Result<()> {
    let data = if letter.data.is_null() {
        Value::Object(Default::default())
    } else {
        letter.data
    };
    sqlx::query!(
        "insert into email (id, kind, to_address, booking_id, staff_id, document_id, data, once, created_at, next_try_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9) on conflict (once) do nothing",
        Uuid::now_v7(),
        letter.kind,
        letter.to,
        letter.booking,
        letter.staff,
        letter.document,
        data,
        letter.once,
        now.to_sqlx(),
    )
    .execute(db)
    .await?;
    Ok(())
}

pub fn routes(routes: Routes) -> Routes {
    routes
}
