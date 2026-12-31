//! Changes to the venue: details, courts, opening hours, prices, marked dates. None of them touches a booking that is
//! already made (FR-44, FR-45).

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::State;
use axum::{Extension, Json};
use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;
use rules::{Money, at_hour, input, words};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;

use super::pictures::must_exist;
use super::setup::hour_name;
use super::{Answer, Change, Court, MarkedDate, OpeningDay, Prices, VenueDetails, Words, in_words};
use crate::auth::Me;
use crate::error::{At, Sent, broke_rule, check};
use crate::once::Once;
use crate::{App, Problem, bookings};

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// One sentence for one field.
pub(super) fn wrong(field: &'static str, fix: impl Into<String>) -> Problem {
    Problem::fields(BTreeMap::from([(field, fix.into())]))
}

// ---------------------------------------------------------------- details

pub async fn put_details(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<VenueDetails>,
) -> Answer {
    let new = checked_details(&form)?;
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let db: &mut PgConnection = &mut change.tx;
    must_exist(db, "photo_id", new.photo_id).await?;
    must_exist(db, "certificate_picture_id", new.certificate_picture_id).await?;
    let old = super::venue_details(db).await?;
    sqlx::query!(
        "insert into venue (trade_name, registered_name, registered_address, tin, branch_code, public_address, phone,
           email, how_to_complain, photo_id, certificate_picture_id)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         on conflict (only_one) do update set trade_name = $1, registered_name = $2, registered_address = $3, tin = $4,
           branch_code = $5, public_address = $6, phone = $7, email = $8, how_to_complain = $9, photo_id = $10,
           certificate_picture_id = $11",
        new.trade_name,
        new.registered_name,
        new.registered_address,
        new.tin,
        new.branch_code,
        new.public_address,
        new.phone,
        new.email,
        new.how_to_complain,
        new.photo_id,
        new.certificate_picture_id,
    )
    .execute(db)
    .await?;
    let old = old.as_ref().map(details_in_words).unwrap_or_default();
    change
        .finish("venue.changed", old, details_in_words(&new))
        .await
}

/// The log shortens what is called "email", because that belongs to a person. This one is the venue's own and public.
fn details_in_words(details: &VenueDetails) -> Words {
    let mut words = in_words(details);
    let email = words.remove("email").unwrap_or_default();
    words.insert("public_email".to_owned(), email);
    words
}

fn checked_details(form: &VenueDetails) -> Result<VenueDetails, Problem> {
    const ADDRESS: &str = "Type the address, 5 to 200 characters";
    const REGISTERED: &str = "Type the registered name, 2 to 120 characters";
    const COMPLAIN: &str = "Say how to complain, in 5 to 300 characters";
    let mut wrong = BTreeMap::new();
    let mut text = |field, checked: input::Checked<String>| {
        check(&mut wrong, field, checked).unwrap_or_default()
    };
    let tin = input::tin(&form.tin).ok().filter(|tin| tin.len() == 9);
    let new = VenueDetails {
        trade_name: text("trade_name", input::name(&form.trade_name)),
        registered_name: text(
            "registered_name",
            input::text(&form.registered_name, 2..=120, REGISTERED),
        ),
        registered_address: text(
            "registered_address",
            input::text(&form.registered_address, 5..=200, ADDRESS),
        ),
        tin: text("tin", tin.ok_or("Type the first 9 digits of the TIN")),
        branch_code: text("branch_code", branch_code(&form.branch_code)),
        public_address: text(
            "public_address",
            input::text(&form.public_address, 5..=200, ADDRESS),
        ),
        phone: text("phone", phone(&form.phone)),
        email: text("email", input::email(&form.email).map(|e| e.value)),
        how_to_complain: text(
            "how_to_complain",
            input::text(&form.how_to_complain, 5..=300, COMPLAIN),
        ),
        photo_id: form.photo_id,
        certificate_picture_id: form.certificate_picture_id,
    };
    if wrong.is_empty() {
        Ok(new)
    } else {
        Err(Problem::fields(wrong))
    }
}

fn branch_code(typed: &str) -> input::Checked<String> {
    let code = typed.trim();
    if (3..=5).contains(&code.len()) && code.bytes().all(|sign| sign.is_ascii_digit()) {
        Ok(code.to_owned())
    } else {
        Err("Type the branch code, 3 to 5 digits, such as 00000")
    }
}

/// A landline or a mobile number, written as people shall read it.
fn phone(typed: &str) -> input::Checked<String> {
    const FIX: &str = "Type a phone number with 7 to 15 digits, such as 0917 123 4567";
    let phone = input::text(typed, 7..=30, FIX)?;
    let digits = phone.bytes().filter(u8::is_ascii_digit).count();
    let allowed = |sign: char| sign.is_ascii_digit() || " +-()".contains(sign);
    if (7..=15).contains(&digits) && phone.chars().all(allowed) {
        Ok(phone)
    } else {
        Err(FIX)
    }
}

// ---------------------------------------------------------------- courts

#[derive(Debug, Deserialize, Serialize)]
pub struct CourtForm {
    name: String,
    active: bool,
}

impl CourtForm {
    fn name(&self) -> Result<String, Problem> {
        input::text(&self.name, 1..=40, "Type a name with 1 to 40 characters")
            .map_err(|fix| wrong("name", fix))
    }
}

fn court_words(name: &str, active: bool) -> Words {
    in_words(&json!({"name": name, "active": active}))
}

fn name_taken(e: sqlx::Error) -> Problem {
    if broke_rule(&e, "court_name_key") {
        return wrong("name", "Another court has this name");
    }
    e.into()
}

pub async fn add_court(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<CourtForm>,
) -> Answer {
    let name = form.name()?;
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    sqlx::query!(
        "insert into court (name, active, position) select $1, $2, coalesce(max(position), 0) + 1 from court",
        name,
        form.active
    )
    .execute(&mut *change.tx)
    .await
    .map_err(name_taken)?;
    change
        .finish("court.added", Words::new(), court_words(&name, form.active))
        .await
}

pub async fn put_court(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<i32>,
    once: Once,
    Sent(form): Sent<CourtForm>,
) -> Answer {
    let name = form.name()?;
    if !form.active {
        // Holds that are over do not count. On its own, before the lock on the court: a new hold locks the court first
        // and then such an old one.
        bookings::sweep(&app).await?;
    }
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let now = change.now;
    let db: &mut PgConnection = &mut change.tx;
    // Waits for everyone who is taking an hour on this court right now.
    // ponytail: someone who read the list of courts a moment before can still get an hour. Read it again after
    // taking the hours, in bookings::take_hours, if that ever happens.
    let old = sqlx::query_as!(
        Court,
        "select id, name, active from court where id = $1 for update",
        id
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(Problem::not_found)?;
    if old.active && !form.active {
        must_be_unused(db, now, &old).await?;
    }
    sqlx::query!(
        "update court set name = $2, active = $3 where id = $1",
        id,
        name,
        form.active
    )
    .execute(db)
    .await
    .map_err(name_taken)?;
    let (old, new) = (
        court_words(&old.name, old.active),
        court_words(&name, form.active),
    );
    change.which = Some(("court", name));
    change.finish("court.changed", old, new).await
}

/// Holds, payments to check and bookings from the running hour on.
async fn must_be_unused(
    db: &mut PgConnection,
    now: jiff::Timestamp,
    court: &Court,
) -> Result<(), Problem> {
    let running = now - jiff::SignedDuration::from_hours(1);
    let ids = sqlx::query_scalar!(
        r#"select booking_id as "id!" from court_hour
           where court_id = $1 and starts_at > $2 and booking_id is not null
           group by booking_id order by min(starts_at)"#,
        court.id,
        running.to_sqlx()
    )
    .fetch_all(&mut *db)
    .await?;
    if ids.is_empty() {
        return Ok(());
    }
    let (count, them) = match ids.len() {
        1 => ("1 coming booking".to_owned(), "it"),
        many => (format!("{many} coming bookings"), "them"),
    };
    let message = format!(
        "{} has {count}. Move {them} first, then switch the court off.",
        court.name
    );
    let lines = bookings::lines(db, &ids).await?;
    Err(Problem::conflict("has_bookings", message).with_data(lines))
}

// ---------------------------------------------------------------- opening hours

#[derive(Debug, Deserialize, Serialize)]
pub struct HoursForm {
    days: Vec<OpeningDay>,
}

pub async fn put_opening_hours(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<HoursForm>,
) -> Answer {
    check_days(&form.days).map_err(|fix| wrong("days", fix))?;
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let db: &mut PgConnection = &mut change.tx;
    let old = super::opening_hours(db).await?;
    sqlx::query!("delete from opening_hours")
        .execute(&mut *db)
        .await?;
    let days: Vec<i16> = form.days.iter().map(|d| d.weekday).collect();
    let opens: Vec<i16> = form.days.iter().map(|d| d.opens).collect();
    let closes: Vec<i16> = form.days.iter().map(|d| d.closes).collect();
    sqlx::query!(
        "insert into opening_hours (weekday, opens, closes)
         select * from unnest($1::smallint[], $2::smallint[], $3::smallint[])",
        &days,
        &opens,
        &closes
    )
    .execute(db)
    .await?;
    change
        .finish(
            "opening_hours.changed",
            days_in_words(&old),
            days_in_words(&form.days),
        )
        .await
}

fn day_name(weekday: i16) -> Option<&'static str> {
    let place = usize::try_from(weekday).ok()?.checked_sub(1)?;
    WEEKDAYS.get(place).copied()
}

fn check_days(days: &[OpeningDay]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let wrong = days.iter().filter_map(|d| {
        let Some(name) = day_name(d.weekday) else {
            return Some("A week has 7 days, from Monday to Sunday.".to_owned());
        };
        if !seen.insert(d.weekday) {
            return Some(format!("{name} is there twice."));
        }
        let fits = (0..=23).contains(&d.opens) && d.closes <= 24 && d.opens < d.closes;
        (!fits).then(|| format!("{name} has to close after it opens, at midnight at the latest."))
    });
    let wrong: Vec<_> = wrong.collect();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join(" "))
    }
}

/// {"Monday": "6 AM to 11 PM"}
fn days_in_words(days: &[OpeningDay]) -> Words {
    let day = |d: &OpeningDay| {
        let moment = |hour: i16| at_hour(date(2000, 1, 1), hour as u8);
        let hours = words::from_to(moment(d.opens), moment(d.closes));
        Some((day_name(d.weekday)?.to_owned(), json!(hours)))
    };
    days.iter().filter_map(day).collect()
}

// ---------------------------------------------------------------- prices

/// `Prices` in web/src/lib/api.ts, as it was typed.
#[derive(Debug, Deserialize, Serialize)]
pub struct PricesForm {
    weekday: Vec<Option<String>>,
    weekend: Vec<Option<String>>,
}

pub async fn put_prices(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<PricesForm>,
) -> Answer {
    let mut wrong = BTreeMap::new();
    let weekday = check(&mut wrong, "weekday", checked_prices(&form.weekday));
    let weekend = check(&mut wrong, "weekend", checked_prices(&form.weekend));
    let (Some(weekday), Some(weekend)) = (weekday, weekend) else {
        return Err(Problem::fields(wrong));
    };
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let db: &mut PgConnection = &mut change.tx;
    let old = super::prices(db).await?;
    sqlx::query!("delete from price").execute(&mut *db).await?;
    sqlx::query!(
        "insert into price (day_type, hour, amount)
         select 'weekday', hour - 1, amount from unnest($1::numeric[]) with ordinality as p(amount, hour)
           where amount is not null
         union all
         select 'weekend', hour - 1, amount from unnest($2::numeric[]) with ordinality as p(amount, hour)
           where amount is not null",
        &weekday[..] as _,
        &weekend[..] as _
    )
    .execute(&mut *db)
    .await?;
    let new = super::prices(db).await?;
    change
        .finish(
            "price.changed",
            prices_in_words(&old),
            prices_in_words(&new),
        )
        .await
}

/// The price of each hour, or a sentence that names the hours whose price is wrong.
fn checked_prices(typed: &[Option<String>]) -> Result<Vec<Option<Money>>, String> {
    if typed.len() != 24 {
        return Err("A day has 24 hours. Please load the page again.".into());
    }
    let mut prices = Vec::new();
    let (mut wrong, mut fix) = (Vec::new(), "");
    for (hour, typed) in (0..).zip(typed) {
        match typed.as_deref().map(input::price).transpose() {
            Ok(price) => prices.push(price),
            Err(sentence) => {
                wrong.push(hour_name(hour));
                fix = sentence;
            }
        }
    }
    if wrong.is_empty() {
        Ok(prices)
    } else {
        Err(format!("{}: {fix}", wrong.join(", ")))
    }
}

/// {"weekday 7 PM": "400.00"}
fn prices_in_words(prices: &Prices) -> Words {
    let lists = [("weekday", &prices.weekday), ("weekend", &prices.weekend)];
    let named = lists.iter().flat_map(|(kind, list)| {
        let price = move |(hour, price): (u8, &Option<Money>)| {
            Some((format!("{kind} {}", hour_name(hour)), json!((*price)?)))
        };
        (0..).zip(list.iter()).filter_map(price)
    });
    named.collect()
}

// ---------------------------------------------------------------- marked dates

#[derive(Debug, Deserialize, Serialize)]
pub struct DatesForm {
    dates: Vec<MarkedDate>,
}

/// Replaces the dates from today on. Older ones stay as they are, so that the desk shows past days with the price
/// they had.
pub async fn put_marked_dates(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<DatesForm>,
) -> Answer {
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let today = rules::day_of(change.now);
    let new = checked_dates(&form.dates, today).map_err(|fix| wrong("dates", fix))?;
    let db: &mut PgConnection = &mut change.tx;
    let old = super::marked_dates(db, today).await?;
    sqlx::query!("delete from marked_date where day >= $1", today.to_sqlx())
        .execute(&mut *db)
        .await?;
    let days: Vec<_> = new.iter().map(|d| d.day.to_sqlx()).collect();
    let notes: Vec<_> = new.iter().map(|d| d.note.clone()).collect();
    sqlx::query!(
        "insert into marked_date (day, note) select * from unnest($1::date[], $2::text[])",
        &days[..] as _,
        &notes
    )
    .execute(db)
    .await?;
    change
        .finish(
            "marked_dates.changed",
            dates_in_words(&old),
            dates_in_words(&new),
        )
        .await
}

fn checked_dates(dates: &[MarkedDate], today: Date) -> Result<Vec<MarkedDate>, String> {
    let mut seen = BTreeSet::new();
    let checked = dates.iter().map(|d| {
        let day = words::day_with_year(d.day);
        if d.day < today {
            return Err(format!("{day} is over. Choose a day from today on."));
        }
        if !seen.insert(d.day) {
            return Err(format!("{day} is there twice."));
        }
        let note = input::text(&d.note, 0..=300, "A note has at most 300 characters.");
        Ok(MarkedDate {
            day: d.day,
            note: note.map_err(|fix| format!("{day}: {fix}"))?,
        })
    });
    checked.collect()
}

/// {"Thu 25 Mar 2027": "Maundy Thursday"}
fn dates_in_words(dates: &[MarkedDate]) -> Words {
    let date = |d: &MarkedDate| {
        let note = Some(d.note.as_str()).filter(|note| !note.is_empty());
        (words::day_with_year(d.day), json!(note.unwrap_or("marked")))
    };
    dates.iter().map(date).collect()
}
