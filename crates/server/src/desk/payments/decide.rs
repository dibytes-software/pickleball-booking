//! What a clerk decides about a payment: correct its number, approve, reject, take a rejection back.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{ApprovalProblem, Money, RejectReason, words};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::record::{Used, record, used_before};
use super::{Standing, input, lock, needed, not_possible, optional, settle, tell};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::error::{At, Sent, broke_rule, check};
use crate::once::Once;
use crate::people::settings::NO_NAME;
use crate::{App, Problem, bookings};

/// The answer to somebody who came too late: who decided and when (GV-36), with the payment as it is now.
async fn decided(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    payment: Uuid,
    otherwise: &str,
) -> Problem {
    match record(app, db, now, payment, None).await {
        Ok(record) => {
            let message = match &record.decision {
                Some(d) => words::already_decided(d.what == "approved", &d.by, d.at),
                None => otherwise.to_owned(),
            };
            Problem::conflict("decided", message).with_data(record)
        }
        Err(problem) => problem,
    }
}

/// The first decision counts.
async fn still_to_decide(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    p: &Standing,
) -> Result<(), Problem> {
    match (p.state.as_str(), &p.decision) {
        ("to_check", None) => Ok(()),
        _ => {
            let otherwise =
                "This booking has lost its court. Its money is settled on the To settle list.";
            Err(decided(app, db, now, p.id, otherwise).await)
        }
    }
}

/// Writes the log, saves the answer and commits. The answer is the payment as it is now.
async fn finish(
    app: &App,
    mut tx: Transaction<'static, Postgres>,
    now: Timestamp,
    payment: Uuid,
    once: Once,
    entry: Entry<'_>,
    used: Option<Vec<Used>>,
) -> Result<Json<Value>, Problem> {
    let answer = record(app, &mut tx, now, payment, used).await?;
    // Last, because everybody else who writes to the log waits from here on.
    activity::write(&mut tx, now, entry).await?;
    let answer = once.after(&mut tx, &answer).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

#[derive(Deserialize, Serialize)]
pub struct CorrectReference {
    reference_number: String,
}

/// POST /api/staff/payments/{id}/reference
pub async fn reference(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
    Sent(sent): Sent<CorrectReference>,
) -> Result<Json<Value>, Problem> {
    let number = input::reference_number(&sent.reference_number);
    let number = needed("reference_number", number)?;

    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &sent).await? {
        return Ok(Json(answer));
    }
    let (p, now) = lock(&app, &mut tx, id).await?;
    still_to_decide(&app, &mut tx, now, &p).await?;
    sqlx::query!(
        "update payment set reference_number = $2, reference_key = $3 where id = $1",
        id,
        number.value,
        number.key
    )
    .execute(&mut *tx)
    .await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "payment.reference_corrected",
        booking: Some(p.booking),
        old: Some(json!({"reference_number": p.reference_number})),
        new: Some(json!({"reference_number": number.value})),
        reason: None,
    };
    finish(&app, tx, now, id, once, entry, None).await
}

#[derive(Deserialize, Serialize)]
pub struct Approve {
    amount_arrived: String,
    reuse_reason: Option<String>,
    paper_number: Option<String>,
}

impl Approve {
    /// The amount, the reason and the paper number.
    fn checked(&self) -> Result<(Money, Option<String>, Option<String>), Problem> {
        let mut wrong = BTreeMap::new();
        let arrived = input::amount_arrived(&self.amount_arrived);
        let arrived = check(&mut wrong, "amount_arrived", arrived);
        let typed = self.reuse_reason.as_deref();
        let reason = optional(&mut wrong, "reuse_reason", typed, input::reason);
        let typed = self.paper_number.as_deref();
        let paper = optional(&mut wrong, "paper_number", typed, input::paper_number);
        match arrived {
            Some(arrived) if wrong.is_empty() => Ok((arrived, reason, paper)),
            _ => Err(Problem::fields(wrong)),
        }
    }
}

/// POST /api/staff/payments/{id}/approve
pub async fn approve(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
    Sent(sent): Sent<Approve>,
) -> Result<Json<Value>, Problem> {
    let (arrived, reason, paper) = sent.checked()?;

    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &sent).await? {
        return Ok(Json(answer));
    }
    let (p, now) = lock(&app, &mut tx, id).await?;
    still_to_decide(&app, &mut tx, now, &p).await?;
    let used = used_before(&app, &mut tx, id).await?;
    let reused = !used.is_empty();
    let extra = rules::check_approval(p.due, arrived, reused, reason.as_deref());
    let extra = extra.map_err(not_approved)?;
    let reason = reason.filter(|_| reused);
    sqlx::query!(
        "update payment set decision = 'approved', decided_by = $2, decided_at = $3, amount_arrived = $4,
           reuse_reason = $5 where id = $1",
        id,
        me.id,
        now.to_sqlx(),
        arrived,
        reason
    )
    .execute(&mut *tx)
    .await?;
    let before = match &paper {
        Some(number) => note_paper_number(&mut tx, now, p.booking, number).await?,
        None => None,
    };
    let document = bookings::confirm(&mut tx, now, p.booking).await?;
    if extra > Money::ZERO {
        settle::add(&mut tx, now, p.booking, id, "extra_amount", extra).await?;
    }
    let entry = Entry {
        by: By::Staff(&me),
        action: "payment.approved",
        booking: Some(p.booking),
        old: before.map(|number| json!({"paper_number": number})),
        new: Some(json!({
            "amount_due": p.due, "amount_arrived": arrived, "reference_number": p.reference_number,
            "used_before": reused, "invoice": document.number, "paper_number": paper,
        })),
        reason: reason.as_deref(),
    };
    finish(&app, tx, now, id, once, entry, Some(used)).await
}

fn not_approved(why: ApprovalProblem) -> Problem {
    let code = match why {
        ApprovalProblem::TooLittle => "too_little",
        ApprovalProblem::ReasonNeeded => "reason_needed",
    };
    Problem::refused(code, why.to_string())
}

/// Before the BIR permit the clerk may already have written the paper invoice. Gives the number that stood there.
async fn note_paper_number(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    number: &str,
) -> Result<Option<String>, Problem> {
    let since = sqlx::query_scalar!("select invoices_since from venue")
        .fetch_optional(&mut *db)
        .await?
        .flatten();
    if rules::makes_invoice(since.map(|t| t.to_jiff()), now) {
        let fix = "Invoices go out by email now. Leave this empty".to_owned();
        return Err(Problem::fields([("paper_number", fix)].into()));
    }
    let noted = sqlx::query_scalar!(
        "update booking set paper_number = $2, paper_date = $3 where id = $1 returning old.paper_number",
        booking,
        number,
        rules::day_of(now).to_sqlx()
    )
    .fetch_one(db)
    .await;
    match noted {
        Err(e) if broke_rule(&e, "booking_paper_number") => Err(Problem::conflict(
            "number_used",
            format!("Paper invoice {number} already belongs to another booking."),
        )),
        before => Ok(before?),
    }
}

#[derive(Deserialize, Serialize)]
pub struct Reject {
    reason: RejectReason,
    note: Option<String>,
    amount_arrived: String,
}

impl Reject {
    fn checked(&self) -> Result<(Money, Option<String>), Problem> {
        let mut wrong = BTreeMap::new();
        let arrived = match input::amount_arrived(&self.amount_arrived) {
            Ok(some) if self.reason == RejectReason::NoMoney && some > Money::ZERO => {
                Err("Type 0.00 when no money arrived, or choose another reason")
            }
            other => other,
        };
        let arrived = check(&mut wrong, "amount_arrived", arrived);
        let typed = self.note.as_deref();
        let note = match self.reason {
            RejectReason::Other => {
                check(&mut wrong, "note", input::reason(typed.unwrap_or_default()))
            }
            _ => optional(&mut wrong, "note", typed, input::reason),
        };
        match arrived {
            Some(arrived) if wrong.is_empty() => Ok((arrived, note)),
            _ => Err(Problem::fields(wrong)),
        }
    }
}

/// POST /api/staff/payments/{id}/reject
pub async fn reject(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
    Sent(sent): Sent<Reject>,
) -> Result<Json<Value>, Problem> {
    let (arrived, note) = sent.checked()?;

    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &sent).await? {
        return Ok(Json(answer));
    }
    let (p, now) = lock(&app, &mut tx, id).await?;
    still_to_decide(&app, &mut tx, now, &p).await?;
    sqlx::query!(
        "update payment set decision = 'rejected', decided_by = $2, decided_at = $3, amount_arrived = $4,
           reject_reason = $5, note = $6 where id = $1",
        id,
        me.id,
        now.to_sqlx(),
        arrived,
        sent.reason.as_str(),
        note
    )
    .execute(&mut *tx)
    .await?;
    // It is no paid booking any more, so it needs no paper invoice.
    sqlx::query!(
        "update booking set state = 'rejected', paper_needed = false where id = $1",
        p.booking
    )
    .execute(&mut *tx)
    .await?;
    bookings::free_hours(&mut tx, p.booking).await?;
    // All the money that is here now stands on the list once, also what a closed court had put there.
    settle::close_open(
        &mut tx,
        now,
        &me,
        p.booking,
        None,
        "The payment was rejected",
    )
    .await?;
    settle::add_all(&mut tx, now, p.booking, "wrong_amount").await?;
    let words = json!({"reason": sent.reason, "note": note});
    tell(&mut tx, now, &p, "not_accepted", None, words).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "payment.rejected",
        booking: Some(p.booking),
        old: None,
        new: Some(json!({
            "amount_due": p.due, "amount_arrived": arrived, "reference_number": p.reference_number,
            "reject_reason": sent.reason, "note": note,
        })),
        reason: Some(sent.reason.sentence(note.as_deref())),
    };
    finish(&app, tx, now, id, once, entry, None).await
}

/// POST /api/staff/payments/{id}/take-back
pub async fn take_back(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    // On its own, before this booking is locked: a hold that ran out must not keep the hours from it.
    bookings::sweep(&app).await?;
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &()).await? {
        return Ok(Json(answer));
    }
    let (p, now) = lock(&app, &mut tx, id).await?;
    if p.state != "rejected" || p.decision.as_deref() != Some("rejected") {
        let otherwise = "This rejection was already taken back.";
        return Err(decided(&app, &mut tx, now, id, otherwise).await);
    }
    if p.refunded > Money::ZERO {
        return Err(not_possible(
            "The money of this payment was already sent back, so there is nothing left to check.",
        ));
    }
    // Deleted on request or after its time (FR-60, FR-61). Nobody is left for a court or an invoice.
    let name = sqlx::query_scalar!("select name from booking where id = $1", p.booking)
        .fetch_one(&mut *tx)
        .await?;
    if name == NO_NAME {
        return Err(not_possible(
            "The personal data of this booking was deleted, so its payment cannot be checked again.",
        ));
    }
    let (has_court, lost_number) = put_back(&mut tx, now, &me, &p).await?;
    // The words of this email also say whether the court is still there.
    let why = json!({"why": "taken_back"});
    tell(&mut tx, now, &p, "checking", None, why).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "payment.taken_back",
        booking: Some(p.booking),
        old: Some(json!({"state": "rejected", "paper_number": lost_number})),
        new: Some(json!({"state": if has_court { "to_check" } else { "no_court" }})),
        reason: None,
    };
    finish(&app, tx, now, id, once, entry, None).await
}

/// Claims the hours again. Free: to check, as it was before the rejection. Taken, or play has started: To settle.
/// Gives whether it has its court again, and the number on paper that it lost.
async fn put_back(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    p: &Standing,
) -> Result<(bool, Option<String>), Problem> {
    let hours: Vec<Timestamp> = sqlx::query_scalar!(
        "select starts_at from booking_line where booking_id = $1 and lost_at is null order by 1",
        p.booking
    )
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .map(|hour| hour.to_jiff())
    .collect();
    let has_court = !hours.is_empty()
        && now < p.starts_at
        && bookings::take_hours(db, p.booking, Some(p.court), &hours)
            .await?
            .is_some();
    settle::close_open(db, now, me, p.booking, None, "The rejection was taken back").await?;
    if has_court {
        // What a closed court had put on the list before the rejection stands there again.
        sqlx::query!(
            "update to_settle s set closed_at = null, closed_by = null, closed_how = null, note = null
             from payment p where p.id = $1 and s.booking_id = p.booking_id and s.why = 'closed_court'
               and s.closed_how = 'other' and s.closed_at = p.decided_at",
            p.id
        )
        .execute(&mut *db)
        .await?;
    }
    sqlx::query!(
        "update payment set decision = null, decided_by = null, decided_at = null, reject_reason = null, note = null,
           amount_arrived = case when $2 then null else nullif(amount_arrived, 0) end where id = $1",
        p.id,
        has_court
    )
    .execute(&mut *db)
    .await?;
    let state = if has_court { "to_check" } else { "no_court" };
    let lost_number = no_longer_rejected(db, p.booking, state).await?;
    if !has_court {
        settle::add_all(db, now, p.booking, "slot_gone").await?;
    }
    Ok((has_court, lost_number))
}

/// The number on paper that is noted there counts again, unless another booking has used it since. Then it goes, and
/// this gives it.
async fn no_longer_rejected(
    db: &mut PgConnection,
    booking: Uuid,
    state: &str,
) -> sqlx::Result<Option<String>> {
    let mut with_number = db.begin().await?;
    let done = sqlx::query!(
        "update booking set state = $2 where id = $1",
        booking,
        state
    )
    .execute(&mut *with_number)
    .await;
    match done {
        Err(e) if broke_rule(&e, "booking_paper_number") => with_number.rollback().await?,
        done => {
            done?;
            with_number.commit().await?;
            return Ok(None);
        }
    }
    sqlx::query_scalar!(
        "update booking set state = $2, paper_number = null, paper_date = null where id = $1
         returning old.paper_number",
        booking,
        state
    )
    .fetch_one(db)
    .await
}
