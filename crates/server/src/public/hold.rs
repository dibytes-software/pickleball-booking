//! The price before anything is held, and the hold for 15 minutes.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::Channel;
use rules::input;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::booking::{PlayerBooking, player_booking};
use super::days;
use crate::bookings::{self, Company, Discount, New, Quote, QuoteRequest};
use crate::error::{Sent, check};
use crate::once::Once;
use crate::people::access::client_address;
use crate::{App, Problem, auth, venue};

/// Whom the limits of GV-22 count: the keys of email and mobile number, and a sign of the internet connection.
pub(super) struct Who {
    email: String,
    mobile: String,
    connection: Vec<u8>,
}

impl Who {
    pub(super) fn new(
        app: &App,
        headers: &HeaderMap,
        email: Option<String>,
        mobile: Option<String>,
    ) -> Self {
        let address = client_address(app, headers);
        Self {
            email: email.unwrap_or_default(),
            mobile: mobile.unwrap_or_default(),
            connection: auth::sign_of(app, &format!("connection {address:?}")),
        }
    }

    /// From here on this connection answers for the booking, until `forget_connections`.
    pub(super) async fn answers_for(
        &self,
        db: &mut PgConnection,
        booking: Uuid,
    ) -> sqlx::Result<()> {
        sqlx::query!(
            "insert into booking_connection (booking_id, connection) values ($1, $2)
             on conflict (booking_id) do update set connection = $2",
            booking,
            self.connection
        )
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Where a booking came from is forgotten as soon as nothing about it waits any more.
pub async fn forget_connections(app: &App) -> Result<(), Problem> {
    // If a late proof brings a booking back at this moment, this fails, and the next round looks again. Otherwise it would
    // wait for the proof and then go by what it has read before.
    let mut tx = (app.db)
        .begin_with("begin isolation level repeatable read")
        .await?;
    sqlx::query!(
        "delete from booking_connection c using booking b
         where b.id = c.booking_id and b.state not in ('held', 'to_check') and not exists (
           select from to_settle t where t.booking_id = b.id and t.why = 'slot_gone' and t.closed_at is null)"
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn quote(
    State(app): State<App>,
    Sent(wish): Sent<QuoteRequest>,
) -> Result<Json<Quote>, Problem> {
    let mut db = app.db.acquire().await?;
    venue::must_be_open(&mut db).await?;
    let quote = bookings::quote(&mut db, app.clock.now(), wish, Channel::Online).await?;
    Ok(Json(quote))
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
        let mut hours = self.hours.clone();
        hours.sort_unstable();
        match (name, email, mobile) {
            (Some(name), Some(email), Some(mobile)) if wrong.is_empty() => Ok(New {
                state: "held",
                channel: Channel::Online,
                court: self.court_id,
                hours,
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
    let key = |of: &Option<input::Keyed>| of.as_ref().map(|of| of.key.clone());
    let who = Who::new(&app, &headers, key(&wanted.email), key(&wanted.mobile));
    // Hours of more than one day are refused further down.
    let day = wanted.hours.first().map(|first| rules::day_of(*first));
    let day = day.unwrap_or_else(|| rules::day_of(app.clock.now()));
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &form).await? {
        return Ok(Json(answer));
    }
    take_turns(&mut tx, &who, day).await?;
    // The clock counts from here, because another tab may have had its turn until now.
    let now = app.clock.now();
    let hours = &wanted.hours;
    venue::must_be_open(&mut tx).await?;
    let opening = venue::opening(&mut tx).await?;
    rules::check_selection(now, &opening, hours, wanted.channel).map_err(bookings::not_for_sale)?;
    refuse_too_many(&app, &mut tx, now, &who).await?;
    let full = full(&app, &mut tx, now, &who, day, hours.len() as i64).await?;
    if let Some(limit) = full.first() {
        return Err(limit.refusal());
    }
    let Some(made) = bookings::make(&mut tx, now, &wanted).await? else {
        tx.rollback().await?;
        return Err(taken(&app, now, hours).await?);
    };
    who.answers_for(&mut tx, made.id).await?;
    let link = auth::booking_link(&app, &made.code, &made.secret);
    let booking = player_booking(&mut tx, now, made.id).await?;
    let answer = once.after(&mut tx, &HoldAnswer { link, booking }).await?;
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

/// Two tabs at the same moment would both count "one so far". So they take turns, until the commit. Everybody takes
/// these locks in the same order, and before any booking, so nobody waits in a circle.
pub(super) async fn take_turns(db: &mut PgConnection, who: &Who, day: Date) -> sqlx::Result<()> {
    let mut turns = [
        format!("hold email {}", who.email),
        format!("hold mobile {}", who.mobile),
        format!("hold connection {:?}", who.connection),
        format!("hold day {day}"),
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
    Ok(())
}

/// GV-22. A hold whose time is over does not count, whether or not it was tidied up.
async fn refuse_too_many(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    who: &Who,
) -> Result<(), Problem> {
    let unpaid = sqlx::query!(
        r#"select count(*) filter (where b.email_key = $1) as "email!",
             count(*) filter (where b.mobile_key = $2) as "mobile!",
             count(*) filter (where c.connection = $3) as "connection!"
           from booking b left join booking_connection c on c.booking_id = b.id
           where b.state = 'held' and b.hold_ends_at > $4"#,
        who.email,
        who.mobile,
        who.connection,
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

/// Which limit of GV-22 for the court hours that wait for money or for a clerk has no room for more.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Limit {
    Person,
    Connection,
    Day,
}

impl Limit {
    pub(super) fn refusal(self) -> Problem {
        let (limit, status, message) = match self {
            Self::Person => {
                let most = rules::OPEN_HOURS_PER_PERSON;
                let message = format!(
                    "At most {most} of your court hours can wait for payment or for our check at a time. Please wait \
                     until we have checked your payment, or ask at the desk."
                );
                ("person", StatusCode::CONFLICT, message)
            }
            Self::Connection => {
                let message = "Too many court hours from this internet connection wait for payment or for our check. \
                               Please wait until we have checked a payment, or ask at the desk.";
                let status = StatusCode::TOO_MANY_REQUESTS;
                ("connection", status, message.to_owned())
            }
            Self::Day => {
                let message = "Too many court hours of this day wait for payment or for our check right now. Please \
                               choose another day, try again later, or ask at the desk.";
                ("day", StatusCode::CONFLICT, message.to_owned())
            }
        };
        ::metrics::counter!("open_hours_refused_total", "limit" => limit).increment(1);
        Problem::new(status, "open_hours", message)
    }
}

/// GV-22. A proof ends the hold, and anybody can invent one. So the hours that no clerk has checked count too, together
/// with the unpaid ones. For a connection also those count that came too late for a court: each of them is work for a
/// clerk, and an email to an address that anybody can make up. `more` hours would come on top.
pub(super) async fn full(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    who: &Who,
    day: Date,
    more: i64,
) -> Result<Vec<Limit>, Problem> {
    let open = sqlx::query!(
        r#"select count(*) filter (where b.email_key = $1) as "email!",
             count(*) filter (where b.mobile_key = $2) as "mobile!",
             count(*) filter (where c.connection = $3) as "connection!",
             count(*) filter (where b.play_day = $4) as "day!",
             (select count(*) from booking_connection l join to_settle t on t.booking_id = l.booking_id
                join booking_line n on n.booking_id = l.booking_id
              where l.connection = $3 and t.why = 'slot_gone' and t.closed_at is null) as "without_court!"
           from booking b join court_hour h on h.booking_id = b.id
             left join booking_connection c on c.booking_id = b.id
           where b.state = 'to_check' or b.state = 'held' and b.hold_ends_at > $5"#,
        who.email,
        who.mobile,
        who.connection,
        day.to_sqlx(),
        now.to_sqlx(),
    )
    .fetch_one(&mut *db)
    .await?;
    let courts = venue::courts(db).await?.len() as i64;
    let hours = venue::opening(db).await?.hours(day);
    let hours = hours.map_or(0, |(opens, closes)| i64::from(closes - opens));
    let of_the_day = rules::most_open_hours_of_a_day(courts * hours);
    let times = i64::from(app.settings.limits_times());
    let person = open.email.max(open.mobile) + more;
    let connection = open.connection + open.without_court + more;
    Ok([
        (Limit::Person, person > rules::OPEN_HOURS_PER_PERSON),
        (
            Limit::Connection,
            connection > rules::OPEN_HOURS_PER_CONNECTION * times,
        ),
        (Limit::Day, open.day + more > of_the_day * times),
    ]
    .into_iter()
    .filter_map(|(limit, full)| full.then_some(limit))
    .collect())
}
