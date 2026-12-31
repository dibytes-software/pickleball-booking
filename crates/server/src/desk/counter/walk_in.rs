//! Walk-ins: paid and confirmed on the spot. Also sales that were written on paper while the app could not be reached.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::input::{self, Keyed};
use rules::{ApprovalProblem, Channel, Money, PaymentMethod};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{BookingRecord, day, record};
use crate::activity::{self, By, Entry};
use crate::auth::{self, Me};
use crate::bookings::{self, Company, Discount, New, Quote, QuoteRequest};
use crate::desk::payments::used_before;
use crate::error::{Sent, broke_rule, check};
use crate::once::Once;
use crate::{App, Problem, venue};

/// `WalkInRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct WalkInRequest {
    court_id: i32,
    hours: Vec<Timestamp>,
    #[serde(default)]
    name: String,
    email: Option<String>,
    mobile: Option<String>,
    method: PaymentMethod,
    reference_number: Option<String>,
    reuse_reason: Option<String>,
    discount: Option<Discount>,
    company: Option<Company>,
    paper: Option<Paper>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Paper {
    pub number: String,
    pub date: Date,
}

/// `WalkInAnswer` in web/src/lib/api.ts.
#[derive(Serialize)]
struct WalkInAnswer {
    link: String,
    booking: BookingRecord,
}

impl WalkInRequest {
    /// Every field checked and cleaned, or a sentence for each wrong one.
    fn checked(&self, me: &Me, today: Date) -> Result<(New, Received, Option<Paper>), Problem> {
        let mut wrong = BTreeMap::new();
        let name = check(&mut wrong, "name", input::name(&self.name));
        let email = filled(&self.email).map(input::email);
        let email = email.and_then(|email| check(&mut wrong, "email", email));
        let mobile = filled(&self.mobile).map(input::mobile);
        let mobile = mobile.and_then(|mobile| check(&mut wrong, "mobile", mobile));
        let company = self.company.as_ref().map(|c| c.checked(&mut wrong));
        let discount = self.discount.as_ref().map(|d| d.checked(&mut wrong));
        if company.is_some() && discount.is_some() {
            wrong.insert("company", input::COMPANY_OR_DISCOUNT.to_owned());
        }
        let number = reference(&mut wrong, self.method, &self.reference_number);
        let reuse_reason = why_again(&mut wrong, &self.reuse_reason);
        let paper = self.paper.as_ref().map(|paper| {
            let number = check(
                &mut wrong,
                "paper.number",
                input::paper_number(&paper.number),
            );
            if paper.date > today {
                let fix = "The day on the paper invoice cannot lie in the future";
                wrong.insert("paper.date", fix.to_owned());
            }
            let number = number.unwrap_or_default();
            let date = paper.date;
            Paper { number, date }
        });
        if !wrong.is_empty() {
            return Err(Problem::fields(wrong));
        }
        let mut hours = self.hours.clone();
        hours.sort_unstable();
        let new = New {
            state: "confirmed",
            channel: channel(paper.is_some()),
            court: Some(self.court_id),
            hours,
            name: name.unwrap_or_default(),
            email,
            mobile,
            company,
            // At the counter the discount is given after a look at the card.
            card_seen: discount.is_some(),
            discount,
            made_by: Some(me.id),
        };
        let money = Received {
            purpose: "booking",
            method: self.method,
            number,
            reuse_reason,
            on: paper.as_ref().map_or(today, |paper| paper.date),
        };
        Ok((new, money, paper))
    }
}

/// The hours of a sale on paper may be over; everything else is for now or later.
fn channel(on_paper: bool) -> Channel {
    if on_paper {
        Channel::Paper
    } else {
        Channel::Counter
    }
}

/// `QuoteRequest` in web/src/lib/api.ts, and whether the sale was written on paper.
#[derive(Deserialize)]
pub struct CounterQuoteRequest {
    #[serde(flatten)]
    wish: QuoteRequest,
    #[serde(default)]
    paper: bool,
}

/// POST /api/staff/quote. Changes nothing.
pub async fn quote(
    State(app): State<App>,
    Sent(form): Sent<CounterQuoteRequest>,
) -> Result<Json<Quote>, Problem> {
    let mut db = app.db.acquire().await?;
    let channel = channel(form.paper);
    let quote = bookings::quote(&mut db, app.clock.now(), form.wish, channel).await?;
    Ok(Json(quote))
}

/// An optional field that was not left empty.
pub(super) fn filled(typed: &Option<String>) -> Option<&str> {
    typed.as_deref().filter(|text| !text.trim().is_empty())
}

/// Cash has no reference number, everything else needs one.
pub(super) fn reference(
    wrong: &mut BTreeMap<&'static str, String>,
    method: PaymentMethod,
    typed: &Option<String>,
) -> Option<Keyed> {
    if method == PaymentMethod::Cash {
        return None;
    }
    let typed = typed.as_deref().unwrap_or_default();
    check(wrong, "reference_number", input::reference_number(typed))
}

/// Why a number counts that was used before.
pub(super) fn why_again(
    wrong: &mut BTreeMap<&'static str, String>,
    typed: &Option<String>,
) -> Option<String> {
    filled(typed).and_then(|typed| check(wrong, "reuse_reason", input::reason(typed)))
}

/// Money that a person took or saw in the wallet just now.
pub(super) struct Received {
    /// "booking", or "difference" for a missing card.
    pub purpose: &'static str,
    pub method: PaymentMethod,
    pub number: Option<Keyed>,
    pub reuse_reason: Option<String>,
    /// The day it counts for in the closing totals.
    pub on: Date,
}

/// Saves it, approved at once. A number that was used before needs a reason, as on the desk (FR-17). Gives the reason
/// if it was needed.
pub(super) async fn receive<'a>(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    booking: Uuid,
    amount: Money,
    money: &'a Received,
) -> Result<Option<&'a str>, Problem> {
    // Two clerks can be shown the same transfer in the same moment. The second one waits here and then sees the first.
    if let Some(number) = &money.number {
        sqlx::query!(
            "select pg_advisory_xact_lock(hashtextextended($1, 0))",
            format!("reference number {}", number.key)
        )
        .execute(&mut *db)
        .await?;
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into payment (id, booking_id, purpose, method, reference_number, reference_key, amount_due,
           amount_arrived, arrived_on, sent_at, decision, decided_by, decided_at)
         values ($1, $2, $3, $4, $5, $6, $7, $7, $8, $9, 'approved', $10, $9)",
        id,
        booking,
        money.purpose,
        money.method.as_str(),
        money.number.as_ref().map(|number| number.value.as_str()),
        money.number.as_ref().map(|number| number.key.as_str()),
        amount,
        money.on.to_sqlx(),
        now.to_sqlx(),
        me.id,
    )
    .execute(&mut *db)
    .await?;
    let used = used_before(app, db, id).await?;
    if used.is_empty() {
        return Ok(None);
    }
    let Some(reason) = money.reuse_reason.as_deref() else {
        let why = ApprovalProblem::ReasonNeeded.to_string();
        return Err(Problem::refused("reason_needed", why).with_data(used));
    };
    sqlx::query!(
        "update payment set reuse_reason = $2 where id = $1",
        id,
        reason
    )
    .execute(db)
    .await?;
    Ok(Some(reason))
}

/// POST /api/staff/walk-ins
pub async fn enter(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<WalkInRequest>,
) -> Result<Json<Value>, Problem> {
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &form).await? {
        return Ok(Json(answer));
    }
    // The clock counts from here, because the same request may have had its turn until now.
    let now = app.clock.now();
    let (new, money, paper) = form.checked(&me, rules::day_of(now))?;
    let opening = venue::opening(&mut tx).await?;
    rules::check_selection(now, &opening, &new.hours, new.channel)
        .map_err(bookings::not_for_sale)?;
    let Some(made) = bookings::make(&mut tx, now, &new).await? else {
        tx.rollback().await?;
        return Err(taken(&app, now, &new.hours).await?);
    };
    if let Some(paper) = &paper {
        cite(&mut tx, made.id, paper).await?;
    }
    let reused = receive(&app, &mut tx, now, &me, made.id, made.total, &money).await?;
    let document = bookings::confirm(&mut tx, now, made.id).await?;
    let line = bookings::lines(&mut tx, &[made.id]).await?.pop();
    let entry = Entry {
        by: By::Staff(&me),
        action: "walk_in.entered",
        booking: Some(made.id),
        old: None,
        new: Some(json!({
            "court": line.map(|line| line.slot.court), "hours": new.hours, "total": made.total,
            "method": money.method, "invoice": document.number, "paper_number": paper.map(|paper| paper.number),
            "discount": new.discount.map(|discount| discount.kind),
        })),
        reason: reused,
    };
    activity::write(&mut tx, now, entry).await?;
    let answer = WalkInAnswer {
        link: auth::booking_link(&app, &made.code, &made.secret),
        booking: record(&mut tx, now, &me, made.id).await?,
    };
    let answer = once.after(&mut tx, &answer).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

/// The invoice that follows cites this number and its day (GV-43).
pub(super) async fn cite(
    db: &mut PgConnection,
    booking: Uuid,
    paper: &Paper,
) -> Result<(), Problem> {
    let written = sqlx::query!(
        "update booking set paper_number = $2, paper_date = $3 where id = $1",
        booking,
        paper.number,
        paper.date.to_sqlx()
    )
    .execute(db)
    .await;
    match written {
        Err(e) if broke_rule(&e, "booking_paper_number") => {
            let number = &paper.number;
            let message = format!("Paper invoice {number} already belongs to another booking.");
            Err(Problem::conflict("number_used", message))
        }
        other => Ok(other.map(|_| ())?),
    }
}

/// Somebody else has at least one of these hours. Says which courts are free, and gives the day as it is now.
/// Call it after the rollback.
pub(super) async fn taken(
    app: &App,
    now: Timestamp,
    hours: &[Timestamp],
) -> Result<Problem, Problem> {
    let mut db = app.db.acquire().await?;
    let on = hours.first().map_or(now, |first| *first);
    let view = day(&mut db, now, rules::day_of(on)).await?;
    let is_taken = |court: i32| {
        let mut taken = view.taken.iter();
        taken.any(|hour| hour.court_id == court && hours.contains(&hour.starts_at))
    };
    let free = view.courts.iter().filter(|court| !is_taken(court.id));
    let free: Vec<_> = free.map(|court| court.name.as_str()).collect();
    let message = if free.is_empty() {
        "This time is taken, and no other court is free.".to_owned()
    } else {
        format!("This time is taken. Free then: {}.", free.join(", "))
    };
    Ok(Problem::conflict("taken", message).with_data(&view))
}
