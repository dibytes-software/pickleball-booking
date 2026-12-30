//! The venue as the owner sets it, the first day, the log, privacy and the nightly clean-up.

use axum::Json;
use axum::extract::State;
use axum::http::Method;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::Money;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::routes::{Routes, Who};
use crate::{App, Problem};

mod setup;

#[cfg(test)]
mod tests;

pub use setup::{SetupStep, setup_missing};

pub fn routes(routes: Routes) -> Routes {
    routes.on(Who::Owner, Method::GET, "/api/staff/settings", get)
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
    let prices = crate::venue::prices(db).await?;
    Ok(Settings {
        venue: venue_details(db).await?,
        courts: courts(db).await?,
        opening_hours: opening_hours(db).await?,
        prices: Prices {
            weekday: prices.weekday,
            weekend: prices.weekend,
        },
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
        r#"select p.id, p.name, p.email, p.role, p.switched_off_at is null as "active!",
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
