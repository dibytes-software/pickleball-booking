//! The price before anything is held, and the hold for 15 minutes.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::Channel;
use rules::input::{self, Keyed};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::booking::{PlayerBooking, player_booking};
use super::days;
use crate::bookings::{self, Company, Discount, New, Quote, QuoteRequest};
use crate::error::{Sent, check};
use crate::once::Once;
use crate::people::access::{Source, client_address};
use crate::{App, Problem, auth, venue};

/// The bookings that came from each internet connection and that nobody has paid or checked yet. Whether that is still
/// so, the database says.
/// ponytail: in the memory of this one program, so a restart forgets them and a second copy counts for itself.
/// A table that is emptied every hour, when the app ever runs in several copies.
#[derive(Clone, Default)]
pub struct ByConnection(Arc<Mutex<HashMap<Source, Vec<Hold>>>>);

/// The booking, and when its 15 minutes are over.
type Hold = (Uuid, Timestamp);

impl ByConnection {
    fn all(&self) -> MutexGuard<'_, HashMap<Source, Vec<Hold>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn of(&self, connection: Source) -> Vec<Uuid> {
        let all = self.all();
        let holds = all.get(&connection).into_iter().flatten();
        holds.map(|(booking, _)| *booking).collect()
    }

    pub(super) fn add(&self, connection: Source, booking: Uuid, ends_at: Timestamp) {
        let mut all = self.all();
        all.entry(connection).or_default().push((booking, ends_at));
    }
}

/// A connection leaves the memory with the last of its bookings that still waits. During its 15 minutes a booking stays
/// in any case, because its transaction may not be over yet.
pub async fn forget_connections(app: &App) -> Result<(), Problem> {
    let now = app.clock.now();
    let over: Vec<Uuid> = {
        let all = app.players.holds.all();
        let over = all.values().flatten().filter(|hold| hold.1 <= now);
        over.map(|hold| hold.0).collect()
    };
    if over.is_empty() {
        return Ok(());
    }
    let open = sqlx::query_scalar!(
        "select id from booking where id = any($1) and state in ('held', 'to_check')",
        &over
    )
    .fetch_all(&app.db)
    .await?;
    app.players.holds.all().retain(|_, holds| {
        holds.retain(|(booking, ends_at)| now < *ends_at || open.contains(booking));
        !holds.is_empty()
    });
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
    let person = email_and_mobile(&wanted);
    let connection = client_address(&app, &headers);
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &form).await? {
        return Ok(Json(answer));
    }
    take_turns(&mut tx, &person, connection).await?;
    // The clock counts from here, because another tab may have had its turn until now.
    let now = app.clock.now();
    let hours = &wanted.hours;
    venue::must_be_open(&mut tx).await?;
    let opening = venue::opening(&mut tx).await?;
    rules::check_selection(now, &opening, hours, wanted.channel).map_err(bookings::not_for_sale)?;
    refuse_too_many(&app, &mut tx, now, &person, connection).await?;
    refuse_too_many_hours(&app, &mut tx, now, &person, connection, hours.len()).await?;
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
    app.players.holds.add(connection, made.id, ends_at);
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

/// How the limits of GV-22 name a person: the keys of email and mobile number.
pub(super) type Person = (String, String);

fn email_and_mobile(wanted: &New) -> Person {
    let key = |of: &Option<Keyed>| of.as_ref().map(|k| k.key.clone()).unwrap_or_default();
    (key(&wanted.email), key(&wanted.mobile))
}

/// Two tabs at the same moment would both count "one so far". So they take turns, until the commit. Everybody takes
/// these locks in the same order, and before any booking, so nobody waits in a circle.
pub(super) async fn take_turns(
    db: &mut PgConnection,
    (email, mobile): &Person,
    connection: Source,
) -> sqlx::Result<()> {
    let mut turns = [
        format!("hold email {email}"),
        format!("hold mobile {mobile}"),
        format!("hold connection {connection:?}"),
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
    (email, mobile): &Person,
    connection: Source,
) -> Result<(), Problem> {
    let from_here = app.players.holds.of(connection);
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

/// GV-22. A proof ends the hold, and anybody can invent one. So the hours that no clerk has checked count too,
/// together with the unpaid ones. `more` hours would come on top.
pub(super) async fn refuse_too_many_hours(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    (email, mobile): &Person,
    connection: Source,
    more: usize,
) -> Result<(), Problem> {
    let from_here = app.players.holds.of(connection);
    let open = sqlx::query!(
        r#"select count(*) filter (where b.email_key = $1) as "email!",
             count(*) filter (where b.mobile_key = $2) as "mobile!",
             count(*) filter (where b.id = any($3)) as "connection!"
           from booking b join court_hour h on h.booking_id = b.id
           where (b.state = 'to_check' or b.state = 'held' and b.hold_ends_at > $4)
             and (b.email_key = $1 or b.mobile_key = $2 or b.id = any($3))"#,
        email,
        mobile,
        &from_here,
        now.to_sqlx(),
    )
    .fetch_one(db)
    .await?;
    let person = open.email.max(open.mobile) + more as i64;
    let times = i64::from(app.settings.limits_times());
    let (limit, status, message) = if person > rules::OPEN_HOURS_PER_PERSON {
        let most = rules::OPEN_HOURS_PER_PERSON;
        let message = format!(
            "At most {most} of your court hours can wait for payment or for our check at a time. Please wait until we \
             have checked your payment, or ask at the desk."
        );
        ("person", StatusCode::CONFLICT, message)
    } else if open.connection + more as i64 > rules::OPEN_HOURS_PER_CONNECTION * times {
        let message = "Too many court hours from this internet connection wait for payment or for our check. Please \
                       wait until we have checked a payment, or ask at the desk.";
        let status = StatusCode::TOO_MANY_REQUESTS;
        ("connection", status, message.to_owned())
    } else {
        return Ok(());
    };
    ::metrics::counter!("open_hours_refused_total", "limit" => limit).increment(1);
    Err(Problem::new(status, "open_hours", message))
}
