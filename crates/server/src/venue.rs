//! What the owner has set: opening hours, prices, courts. Read fresh each time, so a change counts at once.

use rules::{Opening, PriceList};
use serde::Serialize;
use sqlx::PgConnection;

#[derive(Debug, Clone, Serialize)]
pub struct CourtName {
    pub id: i32,
    pub name: String,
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
