//! The "To settle" list: money the venue has without a court for it. An entry leaves it only by a new time, a refund
//! or a written reason.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{Amounts, Money};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{Standing, input, needed, not_possible, standing, tell};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::bookings::{PAGE, Page};
use crate::desk::counter::{SettleLine, settle_lines};
use crate::error::{Asked, At, Sent};
use crate::once::Once;
use crate::{App, Problem};

/// Puts money of one payment on the list.
pub async fn add(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    payment: Uuid,
    why: &str,
    amount: Money,
) -> sqlx::Result<()> {
    sqlx::query!(
        "insert into to_settle (id, booking_id, payment_id, why, amount, created_at) values ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        booking,
        payment,
        why,
        amount,
        now.to_sqlx()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Puts all money on the list that came in for a booking and was not sent back. Where nobody has said how much
/// arrived, it is the amount due.
pub(super) async fn add_all(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    why: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "insert into to_settle (id, booking_id, payment_id, why, amount, created_at)
         select gen_random_uuid(), booking_id, id, $2, coalesce(amount_arrived, amount_due) - refunded_total, $3
         from payment where booking_id = $1 and coalesce(amount_arrived, amount_due) > refunded_total",
        booking,
        why,
        now.to_sqlx()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Takes the open entries of a booking off the list, all or those of one kind, because a decision has overtaken them.
pub(super) async fn close_open(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
    why: Option<&str>,
    note: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "update to_settle set closed_at = $2, closed_by = $3, closed_how = 'other', note = $5
         where booking_id = $1 and closed_at is null and ($4::text is null or why = $4)",
        booking,
        now.to_sqlx(),
        me.id,
        why,
        note
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A booking without a court is over once nothing is left to settle and money went back.
pub(super) async fn finish(db: &mut PgConnection, booking: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "update booking b set state = 'refunded' where b.id = $1 and b.state = 'no_court'
           and not exists (select from to_settle s where s.booking_id = b.id and s.closed_at is null)
           and exists (select from payment p where p.booking_id = b.id and p.refunded_total > 0)",
        booking
    )
    .execute(db)
    .await?;
    Ok(())
}

/// What the newest invoice of a booking still stands for after its credit memos. `None`: nothing was invoiced, or
/// all of it was cancelled.
pub(super) async fn sale_left(
    db: &mut PgConnection,
    booking: Uuid,
) -> sqlx::Result<Option<Amounts>> {
    let sale = sqlx::query!(
        r#"select d.listed - coalesce(sum(m.listed), 0) as "listed!",
             d.before_vat - coalesce(sum(m.before_vat), 0) as "before_vat!",
             d.discount - coalesce(sum(m.discount), 0) as "discount!", d.vat - coalesce(sum(m.vat), 0) as "vat!",
             d.total - coalesce(sum(m.total), 0) as "total!",
             d.vatable_sales - coalesce(sum(m.vatable_sales), 0) as "vatable_sales!",
             d.vat_exempt_sales - coalesce(sum(m.vat_exempt_sales), 0) as "vat_exempt_sales!"
           from sales_document d
             left join sales_document m on m.booking_id = d.booking_id and m.corrects = d.id
           where d.id = (select i.id from sales_document i where i.booking_id = $1 and i.kind = 'invoice'
                         order by i.number desc limit 1)
           group by d.id"#,
        booking
    )
    .fetch_optional(db)
    .await?;
    let sale = sale.map(|d| Amounts {
        listed: d.listed,
        before_vat: d.before_vat,
        discount: d.discount,
        vat: d.vat,
        total: d.total,
        vatable_sales: d.vatable_sales,
        vat_exempt_sales: d.vat_exempt_sales,
    });
    Ok(sale.filter(|sale| sale.total > Money::ZERO))
}

#[derive(Deserialize)]
pub struct After {
    after: Option<Uuid>,
}

/// GET /api/staff/to-settle?after=
pub async fn list(
    State(app): State<App>,
    Asked(asked): Asked<After>,
) -> Result<Json<Page<SettleLine>>, Problem> {
    let mut db = app.db.acquire().await?;
    let mut ids = sqlx::query_scalar!(
        "select s.id from to_settle s
         where s.closed_at is null and ($1::uuid is null
           or (s.created_at, s.id) > (select a.created_at, a.id from to_settle a where a.id = $1))
         order by s.created_at, s.id limit $2",
        asked.after,
        PAGE as i64 + 1
    )
    .fetch_all(&mut *db)
    .await?;
    let more = ids.len() > PAGE;
    ids.truncate(PAGE);
    let next = ids.last().filter(|_| more).map(Uuid::to_string);
    let rows = settle_lines(&mut db, &ids).await?;
    Ok(Json(Page { rows, next }))
}

/// An open entry of the list.
pub(super) struct Open {
    pub id: Uuid,
    pub payment: Uuid,
    pub why: String,
    pub amount: Money,
    pub created_at: Timestamp,
}

#[derive(Deserialize, Serialize)]
pub struct Close {
    how: How,
    note: String,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum How {
    NoMoney,
    Other,
}

/// POST /api/staff/to-settle/{id}/close
pub async fn close(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
    Sent(sent): Sent<Close>,
) -> Result<StatusCode, Problem> {
    let note = needed("note", input::reason(&sent.note))?;

    let mut tx = app.db.begin().await?;
    if once
        .before(&mut tx, app.clock.now(), &sent)
        .await?
        .is_some()
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    let entry = lock_entry(&mut tx, id).await?;
    // Read after the wait for the lock.
    let now = app.clock.now();
    let p = standing(&mut tx, entry.payment).await?;
    match sent.how {
        How::NoMoney => nothing_came(&mut tx, now, &me, &p, &entry, &note).await?,
        How::Other => settled_by_words(&p, &entry)?,
    }
    sqlx::query!(
        "update to_settle set closed_at = $2, closed_by = $3, closed_how = $4, note = $5 where id = $1",
        id,
        now.to_sqlx(),
        me.id,
        match sent.how {
            How::NoMoney => "no_money",
            How::Other => "other",
        },
        note
    )
    .execute(&mut *tx)
    .await?;
    finish(&mut tx, p.booking).await?;
    let log = Entry {
        by: By::Staff(&me),
        action: "to_settle.closed",
        booking: Some(p.booking),
        old: Some(json!({"why": entry.why, "amount": entry.amount})),
        new: Some(json!({"how": sent.how})),
        reason: Some(&note),
    };
    activity::write(&mut tx, now, log).await?;
    once.after(&mut tx, &Value::Null).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Locks the booking of an entry and reads the entry. Refused when somebody has settled it already.
async fn lock_entry(db: &mut PgConnection, id: Uuid) -> Result<Open, Problem> {
    sqlx::query_scalar!(
        "select b.id from booking b join to_settle s on s.booking_id = b.id where s.id = $1 for update of b",
        id
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(Problem::not_found)?;
    let entry = sqlx::query!(
        r#"select s.payment_id, s.why, s.amount, s.created_at, s.closed_at, p.name as "by?"
           from to_settle s left join staff p on p.id = s.closed_by where s.id = $1"#,
        id
    )
    .fetch_one(db)
    .await?;
    if let Some(at) = entry.closed_at {
        let by = entry.by.unwrap_or_default();
        let at = rules::words::time(at.to_jiff());
        return Err(Problem::conflict(
            "settled",
            format!("Already settled by {by}, {at}"),
        ));
    }
    Ok(Open {
        id,
        payment: entry.payment_id,
        why: entry.why,
        amount: entry.amount,
        created_at: entry.created_at.to_jiff(),
    })
}

/// Other words settle an extra amount or a lost hour. A booking without a court would stay like that for good.
fn settled_by_words(p: &Standing, entry: &Open) -> Result<(), Problem> {
    if lost_court(p, entry) {
        return Err(not_possible(
            "This booking has no court. Give it a new time or record a refund, or choose \"No money had arrived\".",
        ));
    }
    Ok(())
}

/// The money of a booking that has no court.
fn lost_court(p: &Standing, entry: &Open) -> bool {
    p.state == "no_court" && matches!(entry.why.as_str(), "slot_gone" | "closed_court")
}

/// The amount of this entry never arrived. For a booking without a court that is the whole payment, which turns into
/// a rejected one (GV-50); otherwise the amount that arrived was typed too high.
async fn nothing_came(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    p: &Standing,
    entry: &Open,
    note: &str,
) -> Result<(), Problem> {
    if p.state == "to_check" {
        return Err(not_possible("Approve or reject the payment first."));
    }
    // Without the money of a difference at the door it still is a paid booking.
    let of_booking = p.purpose == "booking";
    if of_booking && lost_court(p, entry) && p.own_refunded.is_zero() {
        return never_paid(db, now, me, p, note).await;
    }
    let left = p.arrived.unwrap_or(p.due) - entry.amount;
    let approved = p.decision.as_deref() == Some("approved");
    if left < p.own_refunded || (approved && left < p.due) {
        return Err(not_possible(if of_booking && p.state == "confirmed" {
            "This payment was approved with that money. If it never arrived, the owner reverses the approval."
        } else {
            "Staff wrote down that this money arrived. Send it back and record the refund."
        }));
    }
    sqlx::query!(
        "update payment set amount_arrived = $2 where id = $1",
        p.id,
        left
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn never_paid(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    p: &Standing,
    note: &str,
) -> Result<(), Problem> {
    sqlx::query!(
        "update payment set decision = 'rejected', decided_by = $2, decided_at = $3, amount_arrived = 0,
           reject_reason = 'no_money', note = $4 where id = $1",
        p.id,
        me.id,
        now.to_sqlx(),
        note
    )
    .execute(&mut *db)
    .await?;
    // It is no paid booking any more, so it needs no paper invoice.
    sqlx::query!(
        "update booking set state = 'rejected', paper_needed = false where id = $1",
        p.booking
    )
    .execute(&mut *db)
    .await?;
    close_open(db, now, me, p.booking, None, note).await?;
    // A difference that was paid at the door did arrive.
    add_all(db, now, p.booking, "wrong_amount").await?;
    if let Some(sale) = sale_left(db, p.booking).await? {
        crate::sales::credit_memo(db, now, p.booking, &sale, note).await?;
    }
    let words = json!({"reason": "no_money", "note": null});
    tell(db, now, p, "not_accepted", None, words).await?;
    Ok(())
}
