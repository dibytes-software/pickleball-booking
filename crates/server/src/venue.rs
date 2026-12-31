//! What the owner has set: opening hours, prices, courts. Read fresh each time, so a change counts at once.

use rules::{Opening, PriceList};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Problem;

#[derive(Debug, Clone, Serialize)]
pub struct CourtName {
    pub id: i32,
    pub name: String,
}

/// Has the owner finished the setup?
pub async fn is_open(db: &mut PgConnection) -> sqlx::Result<bool> {
    let opened = sqlx::query_scalar!("select opened_at from venue")
        .fetch_optional(db)
        .await?;
    Ok(opened.flatten().is_some())
}

/// Nothing can be booked until then.
pub async fn must_be_open(db: &mut PgConnection) -> Result<(), Problem> {
    if is_open(db).await? {
        return Ok(());
    }
    Err(Problem::conflict("not_open", "Booking is not open yet."))
}

/// `PaymentAccount` in web/src/lib/api.ts.
#[derive(Debug, Clone, Serialize)]
pub struct PaymentAccount {
    pub id: i32,
    pub method: String,
    pub bank_name: Option<String>,
    pub account_name: String,
    pub account_number: String,
    pub qr_picture_id: Option<Uuid>,
}

/// The accounts that players pay to.
pub async fn accounts(db: &mut PgConnection) -> sqlx::Result<Vec<PaymentAccount>> {
    sqlx::query_as!(
        PaymentAccount,
        "select id, method, bank_name, account_name, account_number, qr_picture_id
         from payment_account where active order by id"
    )
    .fetch_all(db)
    .await
}

/// Courts that can be booked, in the order the owner gave them.
pub async fn courts(db: &mut PgConnection) -> sqlx::Result<Vec<CourtName>> {
    sqlx::query_as!(
        CourtName,
        "select id, name from court where active order by position, id"
    )
    .fetch_all(db)
    .await
}

pub async fn opening(db: &mut PgConnection) -> sqlx::Result<Opening> {
    let rows = sqlx::query!("select weekday, opens, closes from opening_hours")
        .fetch_all(db)
        .await?;
    // The table's checks keep every number small and in order.
    let hours = |day: i16| {
        let row = rows.iter().find(|r| r.weekday == day)?;
        Some((row.opens as u8, row.closes as u8))
    };
    Ok(Opening::new([1, 2, 3, 4, 5, 6, 7].map(hours)).unwrap_or_default())
}

pub async fn prices(db: &mut PgConnection) -> sqlx::Result<PriceList> {
    let rows = sqlx::query!("select day_type, hour, amount from price")
        .fetch_all(&mut *db)
        .await?;
    let marked = sqlx::query_scalar!("select day from marked_date")
        .fetch_all(db)
        .await?;
    let of = |day_type: &str| {
        std::array::from_fn(|hour| {
            rows.iter()
                .find(|r| r.day_type == day_type && r.hour as usize == hour)
                .map(|r| r.amount)
        })
    };
    Ok(PriceList {
        weekday: of("weekday"),
        weekend: of("weekend"),
        marked: marked.into_iter().map(|day| day.to_jiff()).collect(),
    })
}
