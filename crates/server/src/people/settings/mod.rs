//! The venue as the owner sets it, the first day, the log, privacy and the nightly clean-up.

use axum::Json;
use axum::extract::{DefaultBodyLimit, State};
use axum::handler::Handler;
use axum::http::Method;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::once::Once;
use crate::routes::{Routes, Who};
use crate::{App, Problem};

mod accounts;
mod cleanup;
mod log;
mod pictures;
mod privacy;
mod setup;
mod venue;

#[cfg(test)]
mod tests;

pub use cleanup::clean_up;
pub use setup::{SetupStep, setup_missing};

pub fn routes(routes: Routes) -> Routes {
    use Who::{Owner, OwnerWithCode};
    let add_picture = pictures::add.layer(DefaultBodyLimit::max(pictures::MAX_BODY));
    routes
        .on(Owner, Method::GET, "/api/staff/settings", get)
        .on(
            OwnerWithCode,
            Method::PUT,
            "/api/staff/settings/venue",
            venue::put_details,
        )
        .on(
            Owner,
            Method::POST,
            "/api/staff/settings/pictures",
            add_picture,
        )
        .on(
            Owner,
            Method::POST,
            "/api/staff/settings/courts",
            venue::add_court,
        )
        .on(
            Owner,
            Method::PUT,
            "/api/staff/settings/courts/{id}",
            venue::put_court,
        )
        .on(
            Owner,
            Method::PUT,
            "/api/staff/settings/opening-hours",
            venue::put_opening_hours,
        )
        .on(
            Owner,
            Method::PUT,
            "/api/staff/settings/prices",
            venue::put_prices,
        )
        .on(
            Owner,
            Method::PUT,
            "/api/staff/settings/marked-dates",
            venue::put_marked_dates,
        )
        .on(
            OwnerWithCode,
            Method::POST,
            "/api/staff/settings/accounts",
            accounts::add,
        )
        .on(
            OwnerWithCode,
            Method::PUT,
            "/api/staff/settings/accounts/{id}",
            accounts::put,
        )
        .on(
            Owner,
            Method::POST,
            "/api/staff/setup/finish",
            setup::finish,
        )
        .on(Owner, Method::GET, "/api/staff/log", log::list)
        .on(
            Owner,
            Method::POST,
            "/api/staff/privacy/find",
            privacy::find,
        )
        .on(
            OwnerWithCode,
            Method::POST,
            "/api/staff/privacy/delete",
            privacy::delete,
        )
}

/// `Settings` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct Settings {
    pub venue: Option<VenueDetails>,
    pub courts: Vec<Court>,
    pub opening_hours: Vec<OpeningDay>,
    pub prices: Prices,
    pub marked_dates: Vec<MarkedDate>,
    pub accounts: Vec<Account>,
    pub staff: Vec<StaffLine>,
    pub setup_missing: Vec<SetupStep>,
    pub open: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VenueDetails {
    pub trade_name: String,
    pub registered_name: String,
    pub registered_address: String,
    pub tin: String,
    pub branch_code: String,
    pub public_address: String,
    pub phone: String,
    pub email: String,
    pub how_to_complain: String,
    pub photo_id: Option<Uuid>,
    pub certificate_picture_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Court {
    pub id: i32,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpeningDay {
    pub weekday: i16,
    pub opens: i16,
    pub closes: i16,
}

#[derive(Debug, Serialize)]
pub struct Prices {
    pub weekday: [Option<Money>; 24],
    pub weekend: [Option<Money>; 24],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkedDate {
    pub day: Date,
    pub note: String,
}

/// `PaymentAccount` in web/src/lib/api.ts, and whether players see it.
#[derive(Debug, Clone, Serialize)]
pub struct Account {
    pub id: i32,
    pub method: String,
    pub bank_name: Option<String>,
    pub account_name: String,
    pub account_number: String,
    pub qr_picture_id: Option<Uuid>,
    pub active: bool,
}

#[derive(Debug, Serialize)]
pub struct StaffLine {
    pub id: i32,
    pub name: String,
    pub email: Option<String>,
    pub role: String,
    pub active: bool,
    /// Has not chosen a password yet.
    pub invited: bool,
    pub last_seen_at: Option<Timestamp>,
}

async fn get(State(app): State<App>) -> Result<Json<Settings>, Problem> {
    let mut db = app.db.acquire().await?;
    Ok(Json(all(&mut db, app.clock.now()).await?))
}

/// Everything on the settings page. Every change of a setting answers with it, from inside its transaction.
pub async fn all(db: &mut PgConnection, now: Timestamp) -> Result<Settings, Problem> {
    Ok(Settings {
        venue: venue_details(db).await?,
        courts: courts(db).await?,
        opening_hours: opening_hours(db).await?,
        prices: prices(db).await?,
        marked_dates: marked_dates(db, rules::day_of(now)).await?,
        accounts: accounts(db).await?,
        staff: staff(db).await?,
        setup_missing: setup_missing(db).await?,
        open: setup::is_open(db).await?,
    })
}

async fn venue_details(db: &mut PgConnection) -> sqlx::Result<Option<VenueDetails>> {
    sqlx::query_as!(
        VenueDetails,
        "select trade_name, registered_name, registered_address, tin, branch_code, public_address, phone, email,
           how_to_complain, photo_id, certificate_picture_id from venue"
    )
    .fetch_optional(db)
    .await
}

async fn courts(db: &mut PgConnection) -> sqlx::Result<Vec<Court>> {
    sqlx::query_as!(
        Court,
        "select id, name, active from court order by position, id"
    )
    .fetch_all(db)
    .await
}

async fn opening_hours(db: &mut PgConnection) -> sqlx::Result<Vec<OpeningDay>> {
    sqlx::query_as!(
        OpeningDay,
        "select weekday, opens, closes from opening_hours order by weekday"
    )
    .fetch_all(db)
    .await
}

async fn prices(db: &mut PgConnection) -> sqlx::Result<Prices> {
    let list = crate::venue::prices(db).await?;
    Ok(Prices {
        weekday: list.weekday,
        weekend: list.weekend,
    })
}

/// Those that still matter: from today on.
async fn marked_dates(db: &mut PgConnection, today: Date) -> sqlx::Result<Vec<MarkedDate>> {
    let rows = sqlx::query!(
        "select day, note from marked_date where day >= $1 order by day",
        today.to_sqlx()
    )
    .fetch_all(db)
    .await?;
    let date = rows.into_iter().map(|r| MarkedDate {
        day: r.day.to_jiff(),
        note: r.note,
    });
    Ok(date.collect())
}

async fn accounts(db: &mut PgConnection) -> sqlx::Result<Vec<Account>> {
    sqlx::query_as!(
        Account,
        "select id, method, bank_name, account_name, account_number, qr_picture_id, active
         from payment_account order by id"
    )
    .fetch_all(db)
    .await
}

/// People who work here first, then those whose account is switched off.
async fn staff(db: &mut PgConnection) -> sqlx::Result<Vec<StaffLine>> {
    let rows = sqlx::query!(
        r#"select p.id as "id!", p.name as "name!", p.email, p.role as "role!", p.switched_off_at is null as "active!",
             p.switched_off_at is null and p.password_set_at is null as "invited!", s.last_used_at as "last_seen_at?"
           from staff p left join session s on s.staff_id = p.id
           order by p.switched_off_at is not null, p.id"#
    )
    .fetch_all(db)
    .await?;
    let line = rows.into_iter().map(|r| StaffLine {
        id: r.id,
        name: r.name,
        email: r.email,
        role: r.role,
        active: r.active,
        invited: r.invited,
        last_seen_at: r.last_seen_at.map(|t| t.to_jiff()),
    });
    Ok(line.collect())
}

// ---------------------------------------------------------------- what every change does

type Answer = Result<Json<Value>, Problem>;

/// Values with readable names, as the log shows them.
type Words = Map<String, Value>;

fn in_words(value: &impl Serialize) -> Words {
    match json!(value) {
        Value::Object(map) => map,
        _ => Words::new(),
    }
}

/// One change of a setting, from the first question to the database to the commit.
struct Change<'a> {
    tx: Transaction<'static, Postgres>,
    now: Timestamp,
    me: &'a Me,
    once: Once,
    /// Names the court or account, where a list of them exists. For the log.
    which: Option<(&'static str, String)>,
}

impl<'a> Change<'a> {
    /// The second value is the answer, if this very form was sent and done before. Changes wait for each other, so two
    /// owners cannot switch off one account each and leave none.
    async fn begin(
        app: &App,
        me: &'a Me,
        once: Once,
        form: &impl Serialize,
    ) -> Result<(Self, Option<Value>), Problem> {
        let now = app.clock.now();
        let mut tx = app.db.begin().await?;
        let done = once.before(&mut tx, now, form).await?;
        sqlx::query!("select pg_advisory_xact_lock(hashtext('settings'))")
            .execute(&mut *tx)
            .await?;
        let change = Self {
            tx,
            now,
            me,
            once,
            which: None,
        };
        Ok((change, done))
    }

    /// Checks that an open venue stays complete, writes what is different now to the log, and answers with all settings.
    async fn finish(mut self, action: &'static str, old: Words, new: Words) -> Answer {
        setup::stay_complete(&mut self.tx, self.now).await?;
        let answer = all(&mut self.tx, self.now).await?;
        let (before, mut after) = (without(&old, &new), without(&new, &old));
        if !before.is_empty() || !after.is_empty() {
            after.extend(
                self.which
                    .take()
                    .map(|(name, value)| (name.to_owned(), json!(value))),
            );
            let entry = Entry {
                by: By::Staff(self.me),
                action,
                booking: None,
                old: Some(Value::Object(before)).filter(|_| !old.is_empty()),
                new: Some(Value::Object(after)),
                reason: None,
            };
            activity::write(&mut self.tx, self.now, entry).await?;
        }
        self.answer(&answer).await
    }

    async fn answer(mut self, answer: &impl Serialize) -> Answer {
        let answer = self.once.after(&mut self.tx, answer).await?;
        self.tx.commit().await?;
        Ok(Json(answer))
    }
}

/// What stands in `these` and not in `others` with the same value.
fn without(these: &Words, others: &Words) -> Words {
    let different = these
        .iter()
        .filter(|(name, value)| others.get(*name) != Some(*value));
    different.map(|(n, v)| (n.clone(), v.clone())).collect()
}
