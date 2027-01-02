//! One payment with everything a clerk needs to decide about it.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use futures_util::TryStreamExt;
use jiff::Timestamp;
use jiff::civil::Date;
use rules::{Amounts, Money};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::bookings::{self, BookingLine, Company, Decision, Discount};
use crate::error::At;
use crate::venue::{self, PaymentAccount};
use crate::{App, Problem};

/// `PaymentRecord` in web/src/lib/api.ts.
#[derive(Debug, Serialize)]
pub struct PaymentRecord {
    now: Timestamp,
    id: Uuid,
    booking: BookingLine,
    amounts: Amounts,
    discount: Option<Discount>,
    company: Option<Company>,
    amount_due: Money,
    method: String,
    reference_number: Option<String>,
    has_picture: bool,
    sent_at: Timestamp,
    urgent: bool,
    used_before: Vec<Used>,
    pub decision: Option<Decision>,
    paper_invoice: bool,
    account: Option<PaymentAccount>,
}

/// The number or the picture of this payment, seen on another one.
#[derive(Debug, Serialize)]
pub struct Used {
    what: &'static str,
    code: String,
    day: Date,
}

/// GET /api/staff/payments/{id}
pub async fn open(
    State(app): State<App>,
    At(id): At<Uuid>,
) -> Result<Json<PaymentRecord>, Problem> {
    let mut db = app.db.acquire().await?;
    let now = app.clock.now();
    record(&app, &mut db, now, id, None).await.map(Json)
}

/// GET /api/staff/payments/{id}/picture
pub async fn picture(
    State(app): State<App>,
    At(id): At<Uuid>,
) -> Result<impl IntoResponse, Problem> {
    let picture = sqlx::query!(
        "select mime, bytes from screenshot where payment_id = $1",
        id
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Problem::not_found)?;
    Ok(([(header::CONTENT_TYPE, picture.mime)], picture.bytes))
}

/// `used` is what `used_before` said, when the caller has just asked it.
pub async fn record(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    id: Uuid,
    used: Option<Vec<Used>>,
) -> Result<PaymentRecord, Problem> {
    let p = sqlx::query!(
        r#"select p.booking_id, p.method, p.reference_number, p.amount_due, p.sent_at, p.decision, p.decided_at,
             p.reject_reason, coalesce(p.note, p.reuse_reason) as note, s.name as "by?",
             exists (select from screenshot f where f.payment_id = p.id) as "has_picture!",
             b.listed, b.discount_kind, b.discount_id_number, b.company_name, b.company_address, b.company_tin,
             (select v.invoices_since from venue v) as invoices_since
           from payment p join booking b on b.id = p.booking_id left join staff s on s.id = p.decided_by
           where p.id = $1"#,
        id
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(Problem::not_found)?;
    let booking = bookings::lines(db, &[p.booking_id]).await?.pop();
    let booking = booking.ok_or_else(Problem::not_found)?;
    let mut accounts = venue::accounts(db).await?.into_iter();
    let account = accounts.find(|account| account.method == p.method);
    let kind = p
        .discount_kind
        .as_deref()
        .and_then(|word| word.parse().ok());
    let sent_at = p.sent_at.to_jiff();
    Ok(PaymentRecord {
        now,
        id,
        amounts: rules::amounts(p.listed, kind),
        discount: kind.map(|kind| Discount {
            kind,
            id_number: p.discount_id_number.unwrap_or_default(),
        }),
        company: p.company_name.map(|name| Company {
            name,
            address: p.company_address.unwrap_or_default(),
            tin: p.company_tin.unwrap_or_default(),
        }),
        amount_due: p.amount_due,
        method: p.method,
        reference_number: p.reference_number,
        has_picture: p.has_picture,
        sent_at,
        urgent: booking.state == "to_check"
            && rules::is_urgent(sent_at, booking.slot.starts_at, now),
        used_before: match used {
            Some(used) => used,
            None => used_before(app, db, id).await?,
        },
        decision: p.decision.zip(p.decided_at).map(|(what, at)| Decision {
            what,
            by: p.by.unwrap_or_default(),
            at: at.to_jiff(),
            reject_reason: p.reject_reason,
            note: p.note,
        }),
        paper_invoice: !rules::makes_invoice(p.invoices_since.map(|t| t.to_jiff()), now),
        account,
        booking,
    })
}

/// Other payments with the same reference number, the same file or a picture that looks the same (GV-34, GV-35).
pub async fn used_before(app: &App, db: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Used>> {
    let p = sqlx::query!(
        "select reference_key, file_hash from payment where id = $1",
        id
    )
    .fetch_one(&mut *db)
    .await?;
    let same = sqlx::query!(
        r#"select b.code, o.arrived_on, coalesce(o.reference_key = $2, false) as "number!",
             coalesce(o.file_hash = $3, false) as "file!"
           from payment o join booking b on b.id = o.booking_id
           where o.id <> $1 and (o.reference_key = $2 or o.file_hash = $3) order by o.sent_at limit 20"#,
        id,
        p.reference_key,
        p.file_hash
    )
    .fetch_all(&mut *db)
    .await?;
    let mut used = Vec::new();
    for other in same {
        let day = other.arrived_on.to_jiff();
        for (what, _) in [("number", other.number), ("picture", other.file)]
            .into_iter()
            .filter(|(_, same)| *same)
        {
            used.push(Used {
                what,
                code: other.code.clone(),
                day,
            });
        }
    }
    compare_picture(app, db, id).await?;
    let same = sqlx::query!(
        "select b.code, o.arrived_on from same_picture s join payment o on o.id = s.other_id
           join booking b on b.id = o.booking_id
         where s.payment_id = $1 and s.other_id <> $1 order by o.sent_at",
        id
    )
    .fetch_all(db)
    .await?;
    used.extend(same.into_iter().map(|other| Used {
        what: "picture",
        code: other.code,
        day: other.arrived_on.to_jiff(),
    }));
    Ok(used)
}

/// Compares the picture of a payment with every other one of the same method and amount, and writes down which look the
/// same. That reads about 2 KB for each, 48 MB after five years for the most common amount, so it is done once: when the
/// proof arrives. Later ones compare themselves with this one. Does nothing if it was done, or without a picture.
pub async fn compare_picture(app: &App, db: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    let p = sqlx::query!(
        r#"select picture_print as "print!", method, amount_due, file_hash from payment
           where id = $1 and picture_print is not null
             and not exists (select from same_picture where payment_id = $1 and other_id = $1)"#,
        id
    )
    .fetch_optional(&mut *db)
    .await?;
    let Some(p) = p else {
        return Ok(());
    };
    let mut same = vec![id];
    {
        // The very same file is found by its hash.
        let mut others = sqlx::query!(
            r#"select o.id, o.picture_print as "print!" from payment o
               where o.method = $2 and o.amount_due = $3 and o.id <> $1 and o.picture_print is not null
                 and o.file_hash is distinct from $4"#,
            id,
            p.method,
            p.amount_due,
            p.file_hash
        )
        .fetch(&mut *db);
        while let Some(other) = others.try_next().await? {
            if pictures::is_same(&p.print, &other.print, app.settings.same_picture_limit) {
                same.push(other.id);
            }
        }
    }
    sqlx::query!(
        "insert into same_picture (payment_id, other_id)
         select $1, id from payment where id = any($2) union select id, $1 from payment where id = any($2)
         order by 1, 2 on conflict do nothing",
        id,
        &same
    )
    .execute(db)
    .await?;
    Ok(())
}
