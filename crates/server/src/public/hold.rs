//! The price before anything is held, and the hold for 15 minutes.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::input::{self, Keyed};
use rules::{Amounts, Channel, DiscountKind, Money, SelectionProblem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::booking::{PlayerBooking, player_booking};
use super::days;
use crate::bookings::{self, Company, Discount};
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
    let quote = price(&mut db, app.clock.now(), &hours, wish.discount).await?;
    Ok(Json(quote))
}

fn in_order(hours: &[Timestamp]) -> Vec<Timestamp> {
    let mut hours = hours.to_vec();
    hours.sort_unstable();
    hours
}

/// Whether these hours can be booked online, and what they cost at this moment.
async fn price(
    db: &mut PgConnection,
    now: Timestamp,
    hours: &[Timestamp],
    discount: Option<DiscountKind>,
) -> Result<Quote, Problem> {
    let refused = |why: SelectionProblem| Problem::refused("hours", why.to_string());
    venue::must_be_open(db).await?;
    let opening = venue::opening(db).await?;
    rules::check_selection(now, &opening, hours, Channel::Online).map_err(refused)?;
    let prices = venue::prices(db).await?;
    let line = |starts_at: &Timestamp| {
        Some(PricedHour {
            starts_at: *starts_at,
            price: prices.price(*starts_at)?,
        })
    };
    let lines: Option<Vec<_>> = hours.iter().map(line).collect();
    // An hour without a price is not for sale.
    let (Some(lines), Some(listed)) = (lines, prices.total(hours)) else {
        return Err(refused(SelectionProblem::Closed));
    };
    Ok(Quote {
        amounts: rules::amounts(listed, discount),
        lines,
    })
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

/// The same after every field was checked and cleaned.
struct Wanted {
    court: Option<i32>,
    hours: Vec<Timestamp>,
    name: String,
    email: Keyed,
    mobile: Keyed,
    company: Option<Company>,
    discount: Option<Discount>,
}

impl HoldRequest {
    fn checked(&self) -> Result<Wanted, Problem> {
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
            (Some(name), Some(email), Some(mobile)) if wrong.is_empty() => Ok(Wanted {
                court: self.court_id,
                hours: in_order(&self.hours),
                name,
                email,
                mobile,
                company,
                discount,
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
    let discount = wanted.discount.as_ref().map(|d| d.kind);
    let quote = price(&mut tx, now, hours, discount).await?;
    refuse_too_many(&app, &mut tx, now, &wanted, &connection).await?;
    let Some((id, link)) = make(&app, &mut tx, now, &wanted, &quote).await? else {
        tx.rollback().await?;
        return Err(taken(&app, now, hours).await?);
    };
    let booking = player_booking(&mut tx, now, id).await?;
    let answer = once.after(&mut tx, &HoldAnswer { link, booking }).await?;
    // Before the commit, while others from this connection still wait. If the commit fails, the booking does not
    // exist and does not count.
    let ends_at = rules::hold_ends_at(now);
    app.players.holds.add(&connection, id, ends_at);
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
    wanted: &Wanted,
    connection: &str,
) -> Result<(), Problem> {
    let (email, mobile) = (&wanted.email.key, &wanted.mobile.key);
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

/// The booking and its private link. `None`: the court is taken, blocked or not in use, and nothing may be kept.
async fn make(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    wanted: &Wanted,
    quote: &Quote,
) -> Result<Option<(Uuid, String)>, Problem> {
    let courts = venue::courts(db).await?;
    let wish = wanted.court;
    // With "Any" the booking needs a court before it can take one, so it starts with the first.
    let first = courts
        .iter()
        .find(|c| wish.is_none_or(|court| court == c.id));
    let Some(first) = first else {
        return Ok(None);
    };
    let id = Uuid::now_v7();
    let secret = auth::new_secret();
    let code = insert(db, now, wanted, &quote.amounts, (id, &secret[..], first.id)).await?;
    let Some(court) = bookings::take_hours(db, now, id, wish, &wanted.hours).await? else {
        return Ok(None);
    };
    if court != first.id {
        sqlx::query!("update booking set court_id = $2 where id = $1", id, court)
            .execute(&mut *db)
            .await?;
    }
    let starts: Vec<_> = quote.lines.iter().map(|l| l.starts_at.to_sqlx()).collect();
    let prices: Vec<Money> = quote.lines.iter().map(|l| l.price).collect();
    sqlx::query!(
        "insert into booking_line (booking_id, starts_at, court_id, price)
         select $1, starts_at, $2, price from unnest($3::timestamptz[], $4::numeric[]) as line(starts_at, price)",
        id,
        court,
        &starts,
        &prices,
    )
    .execute(db)
    .await?;
    Ok(Some((id, auth::booking_link(app, &code, &secret))))
}

/// Writes the booking and gives the code it got.
async fn insert(
    db: &mut PgConnection,
    now: Timestamp,
    wanted: &Wanted,
    amounts: &Amounts,
    (id, secret, court): (Uuid, &[u8], i32),
) -> Result<String, Problem> {
    let (Some(first), Some(last)) = (wanted.hours.first(), wanted.hours.last()) else {
        return Err(Problem::broken("no hours"));
    };
    let company = wanted.company.as_ref();
    let discount = wanted.discount.as_ref();
    loop {
        let code = bookings::new_code(db).await?;
        let new = sqlx::query!(
            "insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key,
               company_name, company_address, company_tin, discount_kind, discount_id_number, court_id, starts_at,
               ends_at, play_day, listed, before_vat, discount, vat, total, made_at, hold_ends_at)
             values ($1, $2, $3, 'held', 'online', $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
               $19, $20, $21, $22, $23, $24)
             on conflict (code) do nothing",
            id,
            code,
            secret,
            wanted.name,
            wanted.email.value,
            wanted.email.key,
            wanted.mobile.value,
            wanted.mobile.key,
            company.map(|c| c.name.as_str()),
            company.map(|c| c.address.as_str()),
            company.map(|c| c.tin.as_str()),
            discount.map(|d| d.kind.as_str()),
            discount.map(|d| d.id_number.as_str()),
            court,
            first.to_sqlx(),
            (*last + SignedDuration::from_hours(1)).to_sqlx(),
            rules::day_of(*first).to_sqlx(),
            amounts.listed,
            amounts.before_vat,
            amounts.discount,
            amounts.vat,
            amounts.total,
            now.to_sqlx(),
            rules::hold_ends_at(now).to_sqlx(),
        )
        .execute(&mut *db)
        .await?;
        // Someone may have drawn the same code at the same moment. Then the table keeps the first, and we draw again.
        if new.rows_affected() == 1 {
            return Ok(code);
        }
    }
}
