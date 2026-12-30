//! The price before anything is held, and the hold for 15 minutes.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::input::{self, Keyed};
use rules::{Amounts, Channel, DiscountKind, Money, SelectionProblem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::booking::{PlayerBooking, player_booking};
use super::days;
use crate::bookings::{self, Company, Discount, New};
use crate::error::{Sent, check};
use crate::once::Once;
use crate::{App, Problem, auth, venue};

/// The unpaid holds that came from each internet connection. Whether they still run, the database says.
/// ponytail: in the memory of this one program, so a restart forgets them and a second copy counts for itself.
/// A table that is emptied every hour, when the app ever runs in several copies.
#[derive(Clone, Default)]
pub struct ByConnection(Arc<Mutex<HashMap<String, Vec<Hold>>>>);

/// The booking, and when its 15 minutes are over.
type Hold = (Uuid, Timestamp);

impl ByConnection {
    fn of(&self, connection: &str, now: Timestamp) -> Vec<Uuid> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, holds| {
            holds.retain(|(_, ends_at)| now < *ends_at);
            !holds.is_empty()
        });
        let holds = all.get(connection).into_iter().flatten();
        holds.map(|(booking, _)| *booking).collect()
    }

    fn add(&self, connection: &str, booking: Uuid, ends_at: Timestamp) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let holds = all.entry(connection.to_owned()).or_default();
        holds.push((booking, ends_at));
    }
}

/// `QuoteRequest` in web/src/lib/api.ts.
#[derive(Deserialize)]
pub struct QuoteRequest {
    hours: Vec<Timestamp>,
    discount: Option<DiscountKind>,
}

#[derive(Serialize)]
pub struct Quote {
    amounts: Amounts,
    lines: Vec<PricedHour>,
}

#[derive(Serialize)]
struct PricedHour {
    starts_at: Timestamp,
    price: Money,
}

pub async fn quote(
    State(app): State<App>,
    Sent(wish): Sent<QuoteRequest>,
) -> Result<Json<Quote>, Problem> {
    let mut db = app.db.acquire().await?;
    let hours = in_order(&wish.hours);
    can_be_booked(&mut db, app.clock.now(), &hours).await?;
    let prices = venue::prices(&mut db).await?;
    let line = |starts_at: &Timestamp| {
        Some(PricedHour {
            starts_at: *starts_at,
            price: prices.price(*starts_at)?,
        })
    };
    let lines: Option<Vec<_>> = hours.iter().map(line).collect();
    // An hour without a price is not for sale.
    let (Some(lines), Some(listed)) = (lines, prices.total(&hours)) else {
        return Err(bookings::not_for_sale(SelectionProblem::Closed));
    };
    Ok(Json(Quote {
        amounts: rules::amounts(listed, wish.discount),
        lines,
    }))
}

fn in_order(hours: &[Timestamp]) -> Vec<Timestamp> {
    let mut hours = hours.to_vec();
    hours.sort_unstable();
    hours
}

async fn can_be_booked(
    db: &mut PgConnection,
    now: Timestamp,
    hours: &[Timestamp],
) -> Result<(), Problem> {
    venue::must_be_open(db).await?;
    let opening = venue::opening(db).await?;
    rules::check_selection(now, &opening, hours, Channel::Online).map_err(bookings::not_for_sale)
}

/// `HoldRequest` in web/src/lib/api.ts. Price, state and everything else that a page might send along is ignored.
#[derive(Deserialize, Serialize)]
pub struct HoldRequest {
    court_id: Option<i32>,
    hours: Vec<Timestamp>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    mobile: String,
    company: Option<Company>,
    discount: Option<Discount>,
}

impl HoldRequest {
    /// The booking to make, after every field was checked and cleaned.
    fn checked(&self) -> Result<New, Problem> {
        let mut wrong = BTreeMap::new();
        let name = check(&mut wrong, "name", input::name(&self.name));
        let email = check(&mut wrong, "email", input::email(&self.email));
        let mobile = check(&mut wrong, "mobile", input::mobile(&self.mobile));
        let company = self.company.as_ref().map(|c| c.checked(&mut wrong));
        let discount = self.discount.as_ref().map(|d| d.checked(&mut wrong));
        if company.is_some() && discount.is_some() {
            wrong.insert("company", input::COMPANY_OR_DISCOUNT.to_owned());
        }
        match (name, email, mobile) {
            (Some(name), Some(email), Some(mobile)) if wrong.is_empty() => Ok(New {
                state: "held",
                channel: Channel::Online,
                court: self.court_id,
                hours: in_order(&self.hours),
                name,
                email: Some(email),
                mobile: Some(mobile),
                company,
                discount,
                card_seen: false,
                made_by: None,
            }),
            _ => Err(Problem::fields(wrong)),
        }
    }
}

#[derive(Serialize)]
struct HoldAnswer {
    link: String,
    booking: PlayerBooking,
}

pub async fn hold(
    State(app): State<App>,
    headers: HeaderMap,
    once: Once,
    Sent(form): Sent<HoldRequest>,
) -> Result<Json<Value>, Problem> {
    let wanted = form.checked()?;
    let connection = auth::connection(&app, &headers);
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &form).await? {
        return Ok(Json(answer));
    }
    let hours = &wanted.hours;
    can_be_booked(&mut tx, now, hours).await?;
    refuse_too_many(&app, &mut tx, now, &wanted, &connection).await?;
    let Some(made) = bookings::make(&mut tx, now, &wanted).await? else {
        tx.rollback().await?;
        return Err(taken(&app, now, hours).await?);
    };
    let link = auth::booking_link(&app, &made.code, &made.secret);
    let booking = player_booking(&mut tx, now, made.id).await?;
    let answer = once.after(&mut tx, &HoldAnswer { link, booking }).await?;
    // Before the commit, while others from this connection still wait. If the commit fails, the booking does not
    // exist and does not count.
    let ends_at = rules::hold_ends_at(now);
    app.players.holds.add(&connection, made.id, ends_at);
    tx.commit().await?;
    Ok(Json(answer))
}

/// Someone else was first. The page shows what is free now.
async fn taken(app: &App, now: Timestamp, hours: &[Timestamp]) -> Result<Problem, Problem> {
    let first = hours.first().copied().unwrap_or(now);
    let mut db = app.db.acquire().await?;
    let view = days::view(&mut db, now, rules::day_of(first)).await?;
    let message = "Someone was faster. Please choose another time or court.";
    Ok(Problem::conflict("taken", message).with_data(view))
}

/// GV-22. A hold whose time is over does not count, whether or not it was tidied up.
async fn refuse_too_many(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    wanted: &New,
    connection: &str,
) -> Result<(), Problem> {
    let key = |of: &Option<Keyed>| of.as_ref().map(|k| k.key.clone()).unwrap_or_default();
    let (email, mobile) = (key(&wanted.email), key(&wanted.mobile));
    // Two tabs at the same moment would both count "one so far". So they take turns, until the commit. Everybody
    // takes these locks in the same order, so nobody waits in a circle.
    let mut turns = [
        format!("hold email {email}"),
        format!("hold mobile {mobile}"),
        format!("hold connection {connection}"),
    ];
    turns.sort_unstable();
    for turn in &turns {
        sqlx::query!(
            "select pg_advisory_xact_lock(hashtextextended($1, 0))",
            turn
        )
        .execute(&mut *db)
        .await?;
    }
    let from_here = app.players.holds.of(connection, now);
    let unpaid = sqlx::query!(
        r#"select count(*) filter (where email_key = $1) as "email!",
             count(*) filter (where mobile_key = $2) as "mobile!",
             count(*) filter (where id = any($3)) as "connection!"
           from booking where state = 'held' and hold_ends_at > $4"#,
        email,
        mobile,
        &from_here,
        now.to_sqlx(),
    )
    .fetch_one(db)
    .await?;
    if rules::too_many_unpaid_holds(unpaid.email, unpaid.mobile, 0) {
        let most = rules::HOLDS_PER_PERSON;
        let message = format!(
            "You already have {most} unpaid holds. Send proof for one of them, or wait until one runs out."
        );
        return Err(Problem::conflict("two_holds", message));
    }
    let times = i64::from(app.settings.limits_times());
    if rules::too_many_unpaid_holds(0, 0, unpaid.connection / times) {
        let message = "Too many unpaid holds from this internet connection. Send proof for one of them, or wait \
                       until one runs out.";
        return Err(Problem::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many",
            message,
        ));
    }
    Ok(())
}
