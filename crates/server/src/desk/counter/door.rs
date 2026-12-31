//! At the door: who came, who did not, and the card behind a legal discount.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{Amounts, AtTheDoor, DiscountKind, DoorAnswer, Money, PaymentMethod, input};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::walk_in::{Paper, Received, cite, receive, reference};
use super::{Change, not_possible};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::bookings::{self, BookingLine};
use crate::desk::payments::settle;
use crate::error::{At, Sent, optional};
use crate::once::Once;
use crate::{App, Problem, sales};

/// `CheckInRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct CheckInRequest {
    code: String,
    #[serde(default)]
    card_seen: bool,
}

/// `DoorAnswer` in web/src/lib/api.ts.
#[derive(Serialize)]
struct Answer {
    answer: &'static str,
    sentence: String,
    booking: Option<BookingLine>,
    card: Option<Card>,
}

#[derive(Serialize)]
struct Card {
    kind: DiscountKind,
    id_number: String,
    name: String,
    to_pay_without: Money,
    /// Noted for the invoice on paper that is cancelled without the card.
    paper_number: Option<String>,
}

/// POST /api/staff/check-in. The scan itself counts.
pub async fn check_in(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<CheckInRequest>,
) -> Result<Json<Value>, Problem> {
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &form).await? {
        return Ok(Json(answer));
    }
    let scanned = form.code.trim();
    let typed = rules::parse_booking_code(scanned);
    // Two scans at once: the second waits here and then finds the first one done.
    let booking = sqlx::query_scalar!(
        "select id from booking where id = coalesce((select booking_id from door_code where token = $1),
           (select id from booking where code = $2)) for update",
        scanned,
        typed.as_deref()
    )
    .fetch_optional(&mut *tx)
    .await?;
    let now = app.clock.now();
    let answer = match booking {
        Some(id) => scan(&mut tx, now, &me, id, &form).await?,
        None => {
            let unknown = rules::at_the_door(now, None);
            Answer {
                answer: unknown.as_str(),
                sentence: unknown.sentence(),
                booking: None,
                card: None,
            }
        }
    };
    let answer = once.after(&mut tx, &answer).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

async fn scan(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
    form: &CheckInRequest,
) -> Result<Answer, Problem> {
    let line = bookings::lines(db, &[booking]).await?.pop();
    let line = line.ok_or_else(Problem::not_found)?;
    let door = Door::of(db, booking, form.code.trim()).await?;
    let says = door.says(now, &line, form.card_seen);
    let card = match says {
        DoorAnswer::Card { kind } => Some(Card {
            kind,
            id_number: door.id_number.clone().unwrap_or_default(),
            name: line.name.clone(),
            to_pay_without: rules::to_pay_without_card(&door.paid),
            paper_number: door.paper_number.clone(),
        }),
        _ => None,
    };
    let line = match says {
        DoorAnswer::In { .. } => let_in(db, now, me, line, door.card_to_see().is_some()).await?,
        _ => line,
    };
    Ok(Answer {
        answer: says.as_str(),
        sentence: says.sentence(),
        booking: Some(line),
        card,
    })
}

/// What the door needs to know beyond the line of the booking.
struct Door {
    discount: Option<DiscountKind>,
    id_number: Option<String>,
    card_seen: bool,
    checked_in_by: Option<String>,
    code_replaced: bool,
    paper_number: Option<String>,
    /// A block took hours, and nobody has settled their money yet.
    to_settle: bool,
    /// Or somebody settled it with a note.
    settled_with_note: bool,
    paid: Amounts,
    /// The money for it that the venue still has.
    kept: Money,
}

impl Door {
    async fn of(db: &mut PgConnection, booking: Uuid, scanned: &str) -> sqlx::Result<Self> {
        let b = sqlx::query!(
            r#"select b.discount_kind, b.discount_id_number, b.card_seen_at is not null as "card_seen!",
                 (select s.name from staff s where s.id = b.checked_in_by) as checked_in_by, b.paper_number,
                 exists (select from door_code d where d.token = $2 and d.replaced_at is not null) as "replaced!",
                 exists (select from to_settle t where t.booking_id = b.id and t.closed_at is null
                           and t.why = 'closed_court') as "to_settle!",
                 exists (select from to_settle t where t.booking_id = b.id and t.closed_how = 'other'
                           and t.why = 'closed_court') as "settled_with_note!",
                 (select coalesce(sum(least(p.amount_due, coalesce(p.amount_arrived, p.amount_due) - p.refunded_total)), 0)
                  from payment p where p.booking_id = b.id and p.decision = 'approved') as "kept!"
               from booking b where b.id = $1"#,
            booking,
            scanned
        )
        .fetch_one(&mut *db)
        .await?;
        Ok(Self {
            discount: b.discount_kind.and_then(|kind| kind.parse().ok()),
            id_number: b.discount_id_number,
            card_seen: b.card_seen,
            checked_in_by: b.checked_in_by,
            code_replaced: b.replaced,
            paper_number: b.paper_number,
            to_settle: b.to_settle,
            settled_with_note: b.settled_with_note,
            paid: bookings::paid_for(db, booking).await?,
            kept: b.kept,
        })
    }

    fn card_to_see(&self) -> Option<DiscountKind> {
        self.discount.filter(|_| !self.card_seen)
    }

    /// A player keeps goodwill (#38). But nobody has decided what to pay after all the money went back, while the venue
    /// has more than the hours cost, or when it may have gone back for a closed hour that was settled with a note.
    fn undecided(&self) -> bool {
        self.kept != self.paid.total
            && (self.kept.is_zero() || self.kept > self.paid.total || self.settled_with_note)
    }

    /// `seen`: the person at the door has just looked at the card.
    fn says(&self, now: Timestamp, line: &BookingLine, seen: bool) -> DoorAnswer {
        let booking = AtTheDoor {
            court: &line.slot.court,
            name: &line.name,
            hours: &line.slot.hours,
            approved: line.state == "confirmed",
            code_replaced: self.code_replaced,
            checked_in: line.checked_in_at.zip(self.checked_in_by.as_deref()),
            card_to_see: self.card_to_see().filter(|_| !seen),
        };
        rules::at_the_door(now, Some(&booking))
    }
}

/// Counts the booking in, once. Whoever was marked "Did not come" has come after all.
async fn let_in(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    line: BookingLine,
    card: bool,
) -> Result<BookingLine, Problem> {
    let counted = sqlx::query!(
        "update booking set checked_in_at = $2, checked_in_by = $3, missed_at = null, missed_by = null,
           card_seen_at = case when $4 then $2 else card_seen_at end
         where id = $1 and checked_in_at is null",
        line.id,
        now.to_sqlx(),
        me.id,
        card
    )
    .execute(&mut *db)
    .await?;
    if counted.rows_affected() != 1 {
        return Err(Problem::broken("a check-in of a locked booking"));
    }
    let missed = line.missed_at.is_some();
    let entry = Entry {
        by: By::Staff(me),
        action: "check_in.done",
        booking: Some(line.id),
        old: missed.then(|| json!({"did_not_come": true})),
        new: Some(json!({
            "card_seen": card.then_some(true), "did_not_come": missed.then_some(false),
        })),
        reason: None,
    };
    activity::write(db, now, entry).await?;
    Ok(BookingLine {
        checked_in_at: Some(now),
        missed_at: None,
        ..line
    })
}

/// `NoCardRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct NoCardRequest {
    method: PaymentMethod,
    reference_number: Option<String>,
    reuse_reason: Option<String>,
    /// Read from the paper. Needed when the booking has such a number.
    paper_number: Option<String>,
}

/// POST /api/staff/bookings/{code}/no-card. The player pays the difference, a credit memo cancels the discounted
/// invoice, a new one follows at the full price less any goodwill, and the player is checked in (GV-11).
pub async fn no_card(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(form): Sent<NoCardRequest>,
) -> Result<Json<Value>, Problem> {
    let mut wrong = BTreeMap::new();
    let number = reference(&mut wrong, form.method, &form.reference_number);
    let why = form.reuse_reason.as_deref();
    let reuse_reason = optional(&mut wrong, "reuse_reason", why, input::reason);
    let paper = form.paper_number.as_deref();
    let paper = optional(&mut wrong, "paper_number", paper, input::paper_number);
    if !wrong.is_empty() {
        return Err(Problem::fields(wrong));
    }
    let mut change = match Change::begin(&app, once, &code, &form).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let (now, id) = (change.now, change.line.id);
    let door = Door::of(&mut change.tx, id, "").await?;
    let kind = match door.says(now, &change.line, false) {
        DoorAnswer::Card { kind } => kind,
        DoorAnswer::In { .. } => return Err(not_possible("This booking needs no card.")),
        other => return Err(not_possible(&other.sentence())),
    };
    // Otherwise one invoice would stand for hours at the full price and for others with the discount.
    if door.to_settle {
        return Err(not_possible(
            "Settle the closed hours of this booking first, with a new time or the money back.",
        ));
    }
    if door.undecided() {
        return Err(not_possible(
            "Money for this booking was sent back already. Ask the owner what the player has to pay now.",
        ));
    }
    if door.paper_number.is_some() {
        as_on_paper(&mut change.tx, now, id, &door, paper.as_deref()).await?;
    }
    let due = rules::to_pay_without_card(&door.paid);
    let money = Received {
        purpose: "difference",
        method: form.method,
        number,
        reuse_reason,
        on: rules::day_of(now),
    };
    let reused = receive(&app, &mut change.tx, now, &me, id, due, &money).await?;
    // While the discount still stands on the booking, because the credit memo names it.
    let reason = "No card at the door";
    let left = settle::sale_left(&mut change.tx, id).await?;
    let left = left.unwrap_or(door.paid);
    let memo = sales::credit_memo(&mut change.tx, now, id, &left, reason).await?;
    let full = rules::amounts(door.paid.listed, None);
    without_discount(&mut change.tx, now, &me, id, &full).await?;
    let sold = rules::invoice_without_card(&door.paid, door.kept);
    let invoice = sales::sale(&mut change.tx, now, id, sold).await?;
    bookings::mail_paper(&mut change.tx, now, id, invoice.id).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "check_in.no_card",
        booking: Some(id),
        old: Some(json!({
            "discount": kind, "total": door.paid.total, "paper_number": door.paper_number,
        })),
        new: Some(json!({
            "discount": null, "total": full.total, "paid_now": due, "method": form.method,
            "credit_memo": memo.and_then(|memo| memo.number), "invoice": invoice.number, "paper_number": null,
            "cancelled_paper": paper.filter(|_| door.paper_number.is_some()),
        })),
        reason: reused,
    };
    change.finish(&me, entry).await
}

/// The noted number may be mistyped, and then it belongs to another paper. So the one that is cancelled next is the one
/// that the person at the door reads from the paper.
async fn as_on_paper(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    door: &Door,
    typed: Option<&str>,
) -> Result<(), Problem> {
    let Some(number) = typed else {
        let noted = door.paper_number.as_deref().unwrap_or_default();
        let fix = format!("Type the number that stands on the paper invoice. {noted} was noted");
        return Err(Problem::fields([("paper_number", fix)].into()));
    };
    let paper = Paper {
        number: number.to_owned(),
        date: rules::day_of(now),
    };
    cite(db, booking, &paper).await
}

/// The full price, and checked in. A paper invoice over the discounted price does not count any more, so before the
/// permit the booking waits for a new number.
async fn without_discount(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
    full: &Amounts,
) -> sqlx::Result<()> {
    sqlx::query!(
        "insert into cancelled_paper_number (number)
         select paper_number from booking where id = $1 and paper_number is not null",
        booking
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "update booking set discount_kind = null, discount_id_number = null, listed = $2, before_vat = $3,
           discount = $4, vat = $5, total = $6, paper_needed = false, paper_number = null, paper_date = null,
           checked_in_at = $7, checked_in_by = $8, missed_at = null, missed_by = null
         where id = $1",
        booking,
        full.listed,
        full.before_vat,
        full.discount,
        full.vat,
        full.total,
        now.to_sqlx(),
        me.id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// POST /api/staff/bookings/{code}/undo-check-in
pub async fn undo_check_in(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    if change.line.checked_in_at.is_none() {
        return Err(not_possible("This booking is not checked in."));
    }
    sqlx::query!(
        "update booking set checked_in_at = null, checked_in_by = null where id = $1",
        change.line.id
    )
    .execute(&mut *change.tx)
    .await?;
    finish(change, &me, "check_in.undone").await
}

/// POST /api/staff/bookings/{code}/missed
pub async fn missed(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let b = &change.line;
    if b.state != "confirmed" {
        return Err(not_possible("Only a confirmed booking can be marked."));
    }
    if b.checked_in_at.is_some() {
        return Err(not_possible("The player is checked in. Undo that first."));
    }
    if b.missed_at.is_some() {
        return Err(not_possible("This is already marked."));
    }
    if !rules::can_mark_missed(b.slot.starts_at, change.now) {
        return Err(not_possible("Play has not started yet."));
    }
    sqlx::query!(
        "update booking set missed_at = $2, missed_by = $3 where id = $1",
        b.id,
        change.now.to_sqlx(),
        me.id
    )
    .execute(&mut *change.tx)
    .await?;
    finish(change, &me, "missed.noted").await
}

/// POST /api/staff/bookings/{code}/undo-missed
pub async fn undo_missed(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let mut change = match Change::begin(&app, once, &code, &()).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    if change.line.missed_at.is_none() {
        return Err(not_possible("This booking is not marked."));
    }
    sqlx::query!(
        "update booking set missed_at = null, missed_by = null where id = $1",
        change.line.id
    )
    .execute(&mut *change.tx)
    .await?;
    finish(change, &me, "missed.undone").await
}

/// The action says it all: there is no other old or new value.
async fn finish(change: Change, me: &Me, action: &'static str) -> Result<Json<Value>, Problem> {
    let entry = Entry {
        by: By::Staff(me),
        action,
        booking: Some(change.line.id),
        old: None,
        new: None,
        reason: None,
    };
    change.finish(me, entry).await
}
