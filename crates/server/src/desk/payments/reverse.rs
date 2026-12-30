//! The owner undoes an approval (GV-38).

use axum::extract::State;
use axum::{Extension, Json};
use rules::Money;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Standing, input, needed, not_possible, settle, standing_of, tell};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::desk::counter::Change;
use crate::error::{At, Sent};
use crate::once::Once;
use crate::{App, Problem, sales};

#[derive(Deserialize, Serialize)]
pub struct Reverse {
    reason: String,
}

/// POST /api/staff/bookings/{code}/reverse
pub async fn reverse(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(sent): Sent<Reverse>,
) -> Result<Json<Value>, Problem> {
    let reason = needed("reason", input::reason(&sent.reason))?;

    let mut change = match Change::begin(&app, once, &code, &sent).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let (tx, now) = (&mut change.tx, change.now);
    let p = standing_of(tx, change.line.id).await?;
    may_be_reversed(&p)?;
    sqlx::query!(
        "update payment set decision = null, decided_by = null, decided_at = null, amount_arrived = null,
           note = null, reuse_reason = null where id = $1",
        p.id
    )
    .execute(&mut **tx)
    .await?;
    // The court stays taken. A walk-in has never waited, so it waits since the sale. It is no paid booking any more:
    // a paper invoice that nobody has written yet is not missing now.
    sqlx::query!(
        "update booking b set state = 'to_check', proof_at = coalesce(b.proof_at, p.sent_at),
           paper_needed = b.paper_needed and b.paper_number is not null
         from payment p where p.id = $1 and b.id = p.booking_id",
        p.id
    )
    .execute(&mut **tx)
    .await?;
    let extra = Some("extra_amount");
    settle::close_open(tx, now, &me, p.booking, extra, &reason).await?;
    let sale = settle::sale_left(tx, p.booking).await?;
    let memo = match &sale {
        Some(sale) => sales::credit_memo(tx, now, p.booking, sale, &reason).await?,
        None => None,
    };
    let why = json!({"why": "reversed"});
    tell(tx, now, &p, "checking", None, why).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "payment.reversed",
        booking: Some(p.booking),
        old: Some(json!({"amount_arrived": p.arrived})),
        new: Some(json!({"credit_memo": memo.and_then(|memo| memo.number)})),
        reason: Some(&reason),
    };
    change.finish(&me, entry).await
}

/// Also after the check-in or "did not come": both are facts about the evening and stay noted. Not after money went
/// back, because what is left is no longer the payment that a clerk could check against the wallet.
fn may_be_reversed(p: &Standing) -> Result<(), Problem> {
    let problem = match p.state.as_str() {
        "confirmed" if p.refunded > Money::ZERO => {
            "Money was already sent back for this booking, so its approval cannot be reversed any more."
        }
        "confirmed" => return Ok(()),
        "to_check" => "This payment is waiting to be checked already.",
        "no_court" => "This booking has lost its court. Settle its money on the To settle list.",
        _ => "This booking has no approval that could be reversed.",
    };
    Err(not_possible(problem))
}
