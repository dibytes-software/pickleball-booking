//! What everyone may know about the venue.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use rules::Money;
use serde::Serialize;
use uuid::Uuid;

use crate::error::At;
use crate::people::access;
use crate::{App, Problem, venue};

/// `Venue` in web/src/lib/api.ts.
#[derive(Serialize, Default)]
pub struct Venue {
    now: Timestamp,
    open: bool,
    test_copy: bool,
    /// The first venue, where owners also add others.
    home: bool,
    /// Only while booking is closed: nobody can sign in as owner yet.
    no_owner: bool,
    trade_name: String,
    registered_name: String,
    public_address: String,
    phone: String,
    email: String,
    how_to_complain: String,
    photo: Option<Photo>,
    certificate: Certificate,
    opening_hours: Vec<OpeningDay>,
    prices: Prices,
    marked_dates: Vec<Date>,
    last_day: Date,
}

#[derive(Serialize)]
struct Photo {
    id: Uuid,
    width: i32,
    height: i32,
}

#[derive(Serialize, Default)]
struct Certificate {
    picture_id: Option<Uuid>,
    number: Option<String>,
}

#[derive(Serialize)]
struct OpeningDay {
    weekday: i16,
    opens: i16,
    closes: i16,
}

#[derive(Serialize, Default)]
struct Prices {
    weekday: [Option<Money>; 24],
    weekend: [Option<Money>; 24],
}

/// The last day that can be booked online.
pub fn last_day(now: Timestamp) -> Date {
    rules::day_of(now).saturating_add(rules::DAYS_AHEAD.days())
}

pub async fn venue(State(app): State<App>) -> Result<Json<Venue>, Problem> {
    let now = app.clock.now();
    let mut db = app.db.acquire().await?;
    let row = sqlx::query!(
        r#"select v.trade_name as "trade_name!", v.registered_name as "registered_name!",
             v.public_address as "public_address!", v.phone as "phone!", v.email as "email!",
             v.how_to_complain as "how_to_complain!", v.certificate_picture_id, v.certificate_number, v.opened_at,
             p.id as "photo?", p.width as "width?", p.height as "height?"
           from venue v left join picture p on p.id = v.photo_id"#
    )
    .fetch_optional(&mut *db)
    .await?;
    let closed = Venue {
        now,
        test_copy: app.settings.test_copy,
        home: app.is_first(),
        last_day: last_day(now),
        ..Default::default()
    };
    let Some(row) = row else {
        let no_owner = !access::has_owner(&mut *db).await?;
        return Ok(Json(Venue { no_owner, ..closed }));
    };
    if row.opened_at.is_none() {
        // The rest is still being typed in and nobody's business.
        let trade_name = row.trade_name;
        return Ok(Json(Venue {
            no_owner: !access::has_owner(&mut *db).await?,
            trade_name,
            ..closed
        }));
    }
    let opening_hours = sqlx::query_as!(
        OpeningDay,
        "select weekday, opens, closes from opening_hours order by weekday"
    )
    .fetch_all(&mut *db)
    .await?;
    let prices = venue::prices(&mut db).await?;
    // Only those that matter for a day that can be booked.
    let bookable = rules::day_of(now)..=closed.last_day;
    let marked_dates = prices.marked.range(bookable).copied().collect();
    let photo = row.photo.zip(row.width.zip(row.height));
    Ok(Json(Venue {
        open: true,
        trade_name: row.trade_name,
        registered_name: row.registered_name,
        public_address: row.public_address,
        phone: row.phone,
        email: row.email,
        how_to_complain: row.how_to_complain,
        photo: photo.map(|(id, (width, height))| Photo { id, width, height }),
        certificate: Certificate {
            picture_id: row.certificate_picture_id,
            number: row.certificate_number,
        },
        opening_hours,
        marked_dates,
        prices: Prices {
            weekday: prices.weekday,
            weekend: prices.weekend,
        },
        ..closed
    }))
}

/// A picture that the venue shows to everyone. Anything else that was ever uploaded is "Not found" here.
pub async fn picture(
    State(app): State<App>,
    At(id): At<Uuid>,
) -> Result<impl IntoResponse, Problem> {
    let row = sqlx::query!(
        "select mime, bytes from picture where id = $1
           and (exists (select from venue where photo_id = $1 or certificate_picture_id = $1)
             or exists (select from payment_account where qr_picture_id = $1))",
        id
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Problem::not_found)?;
    // A changed picture has a new id, so this one can be kept for good.
    let keep = "public, max-age=31536000, immutable".to_owned();
    let headers = [
        (header::CONTENT_TYPE, row.mime),
        (header::CACHE_CONTROL, keep),
    ];
    Ok((headers, row.bytes))
}
