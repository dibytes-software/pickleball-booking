//! Money that a clerk sent back by hand is written down (GV-12, GV-44, GV-50).

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::{Money, PaymentMethod, RefundProblem, words};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::settle::{self, Open};
use super::{Standing, input, not_possible, standing_of, tell};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::desk::counter::Change;
use crate::error::{At, Sent, check, optional};
use crate::once::Once;
use crate::{App, Problem, sales};

#[derive(Deserialize, Serialize)]
pub struct Refund {
    to_settle_id: Option<Uuid>,
    amount: String,
    method: PaymentMethod,
    reference_number: Option<String>,
    refunded_on: Date,
    reason: String,
}

/// The form with cleaned fields.
struct Back {
    amount: Money,
    method: PaymentMethod,
    reference_number: Option<String>,
    on: Date,
    reason: String,
}

impl Refund {
    fn checked(&self, today: Date) -> Result<Back, Problem> {
        let mut wrong = BTreeMap::new();
        let amount = check(&mut wrong, "amount", input::amount_arrived(&self.amount));
        let typed = self.reference_number.as_deref();
        let number = match self.method {
            PaymentMethod::Cash => optional(
                &mut wrong,
                "reference_number",
                typed,
                input::reference_number,
            ),
            _ => check(
                &mut wrong,
                "reference_number",
                input::reference_number(typed.unwrap_or_default()),
            ),
        };
        if self.refunded_on > today {
            let fix = "Choose the day the money was sent, today or earlier";
            wrong.insert("refunded_on", fix.to_owned());
        }
        let reason = check(&mut wrong, "reason", input::reason(&self.reason));
        match (amount, reason) {
            (Some(amount), Some(reason)) if wrong.is_empty() => Ok(Back {
                amount,
                method: self.method,
                reference_number: number.map(|number| number.value),
                on: self.refunded_on,
                reason,
            }),
            _ => Err(Problem::fields(wrong)),
        }
    }
}

/// One payment of the booking. The second one is a difference paid at the door.
struct Paid {
    id: Uuid,
    /// Where nobody has said how much arrived, sending money back says that the amount due did.
    came: Money,
    refunded: Money,
    on: Date,
}

/// POST /api/staff/bookings/{code}/refund
pub async fn refund(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(sent): Sent<Refund>,
) -> Result<Json<Value>, Problem> {
    let back = sent.checked(rules::day_of(app.clock.now()))?;

    let mut change = match Change::begin(&app, once, &code, &sent).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let (tx, now) = (&mut change.tx, change.now);
    let p = standing_of(tx, change.line.id).await?;
    if p.state == "to_check" {
        return Err(not_possible("Approve or reject the payment first."));
    }
    let mut payments = payments(tx, p.booking).await?;
    let stays = money_that_stays(&payments, &back)?;
    let listed = listed(tx, p.booking, sent.to_settle_id, back.amount).await?;
    let why = listed.as_ref().map(|entry| entry.why.as_str());
    let memo = lower_sale(tx, now, &p, why, stays, &back).await?;
    if let Some(entry) = &listed {
        payments.sort_by_key(|payment| payment.id != entry.payment);
        take_off_list(tx, now, &me, p.booking, entry, back.amount).await?;
    }
    let entry = listed.as_ref().map(|entry| entry.id);
    let document = memo.map(|memo| memo.id);
    write_down(tx, now, &me, &payments, &back, entry, document).await?;
    settle::finish(tx, p.booking).await?;
    let words = json!({
        "amount": back.amount, "reference_number": back.reference_number, "method": back.method,
    });
    tell(tx, now, &p, "money_back", document, words).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "refund.recorded",
        booking: Some(p.booking),
        old: None,
        new: Some(json!({
            "amount": back.amount, "method": back.method, "reference_number": back.reference_number,
            "refunded_on": back.on, "credit_memo": memo.and_then(|memo| memo.number),
        })),
        reason: Some(&back.reason),
    };
    change.finish(&me, entry).await
}

async fn payments(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<Vec<Paid>> {
    sqlx::query_as!(
        Paid,
        r#"select id, coalesce(amount_arrived, amount_due) as "came!", refunded_total as refunded, arrived_on as on
           from payment where booking_id = $1 order by purpose"#,
        booking
    )
    .fetch_all(db)
    .await
}

/// Refunds never add up to more than what was paid. Gives what the venue still has afterwards.
fn money_that_stays(payments: &[Paid], back: &Back) -> Result<Money, Problem> {
    let paid: Money = payments.iter().map(|payment| payment.came).sum();
    let refunded: Money = payments.iter().map(|payment| payment.refunded).sum();
    rules::check_refund(paid, refunded, back.amount).map_err(|e| match e {
        RefundProblem::Nothing => Problem::fields([("amount", e.to_string())].into()),
        RefundProblem::TooMuch => Problem::refused("too_much", e.to_string()),
    })?;
    if payments.iter().all(|payment| back.on < payment.on) {
        let fix = "The money cannot go back before it came in".to_owned();
        return Err(Problem::fields([("refunded_on", fix)].into()));
    }
    Ok(paid - refunded - back.amount)
}

/// The entry this refund settles. Without its id it is the one of this booking, best the one with the same amount, so
/// that money which went back never stays on the list. `None`: nothing of this booking stands there.
async fn listed(
    db: &mut PgConnection,
    booking: Uuid,
    id: Option<Uuid>,
    amount: Money,
) -> Result<Option<Open>, Problem> {
    let entry = sqlx::query_as!(
        Open,
        "select id, payment_id as payment, why, amount, created_at from to_settle
         where booking_id = $1 and closed_at is null and ($2::uuid is null or id = $2)
         order by amount = $3 desc, created_at, id limit 1",
        booking,
        id,
        amount
    )
    .fetch_optional(db)
    .await?;
    match entry {
        None if id.is_some() => Err(Problem::conflict(
            "settled",
            "This entry was settled already. Please look at the list again.",
        )),
        Some(entry) if amount > entry.amount => {
            let there = words::pesos(entry.amount);
            let message =
                format!("The To settle list has {there} for this. Send back no more than that.");
            Err(Problem::refused("too_much", message))
        }
        entry => Ok(entry),
    }
}

/// Less money for a sale means a credit memo, if there is an invoice. Extra money was never part of a sale.
async fn lower_sale(
    db: &mut PgConnection,
    now: Timestamp,
    p: &Standing,
    why: Option<&str>,
    stays: Money,
    back: &Back,
) -> Result<Option<sales::Issued>, Problem> {
    let Some(sale) = settle::sale_left(db, p.booking).await? else {
        return Ok(None);
    };
    let lowered = match why {
        Some("closed_court") => back.amount.min(sale.total),
        Some(_) => return Ok(None),
        // Nothing was listed: the invoice cannot stand for more than the money that stays.
        None => sale.total - stays,
    };
    if lowered <= Money::ZERO {
        return Ok(None);
    }
    let b = sqlx::query!(
        "select b.discount_kind, (select sum(l.price) from booking_line l
           where l.booking_id = b.id and l.lost_at is null and b.state = 'confirmed') as kept
         from booking b where b.id = $1",
        p.booking
    )
    .fetch_one(&mut *db)
    .await?;
    let kind = b.discount_kind.and_then(|word| word.parse().ok());
    let lost = rules::part_lost(&sale, b.kept.unwrap_or_default(), kind);
    let amounts = if lost.total == lowered {
        lost
    } else {
        rules::share_of(&sale, lowered)
    };
    sales::credit_memo(db, now, p.booking, &amounts, &back.reason).await
}

/// Closes the entry. If less than its amount went back, the rest stays on the list in the same place.
async fn take_off_list(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
    entry: &Open,
    amount: Money,
) -> sqlx::Result<()> {
    sqlx::query!(
        "update to_settle set closed_at = $2, closed_by = $3, closed_how = 'refund' where id = $1",
        entry.id,
        now.to_sqlx(),
        me.id
    )
    .execute(&mut *db)
    .await?;
    let rest = entry.amount - amount;
    if rest > Money::ZERO {
        settle::add(
            db,
            entry.created_at,
            booking,
            entry.payment,
            &entry.why,
            rest,
        )
        .await?;
    }
    Ok(())
}

/// Takes the amount from one payment after the other, because no payment gives back more than it brought.
async fn write_down(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    payments: &[Paid],
    back: &Back,
    entry: Option<Uuid>,
    memo: Option<Uuid>,
) -> sqlx::Result<()> {
    let mut rest = back.amount;
    for payment in payments {
        let part = rest.min(payment.came - payment.refunded);
        if part <= Money::ZERO {
            continue;
        }
        sqlx::query!(
            "insert into refund (id, payment_id, to_settle_id, credit_memo_id, amount, method, reference_number,
               refunded_on, reason, made_at, made_by) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            Uuid::now_v7(),
            payment.id,
            entry,
            memo,
            part,
            back.method.as_str(),
            back.reference_number,
            back.on.to_sqlx(),
            back.reason,
            now.to_sqlx(),
            me.id
        )
        .execute(&mut *db)
        .await?;
        sqlx::query!(
            "update payment set amount_arrived = $2, refunded_total = refunded_total + $3 where id = $1",
            payment.id,
            payment.came,
            part
        )
        .execute(&mut *db)
        .await?;
        rest -= part;
    }
    Ok(())
}
