//! Invoices, credit memos, payment receipts, totals and lists.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::Amounts;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::broke_rule;
use crate::routes::Routes;
use crate::{App, Problem};

pub fn routes(routes: Routes) -> Routes {
    routes
}

/// A document that was just written, inside the transaction of the change that needs it.
#[derive(Clone, Copy, Debug)]
pub struct Issued {
    pub id: Uuid,
    /// Payment receipts have none.
    pub number: Option<i32>,
}

/// The paper for a booking that was just confirmed and paid (approval, walk-in, difference at the door):
/// an invoice once the permit is in, before that a payment receipt, and the booking waits for a paper number.
/// Call it after the booking has its final amounts, and before writing the log.
pub async fn paper_for_sale(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
) -> Result<Issued, Problem> {
    let since = sqlx::query_scalar!("select invoices_since from venue")
        .fetch_optional(&mut *db)
        .await?
        .flatten();
    let invoice = rules::makes_invoice(since.map(|t| t.to_jiff()), now);
    let number = if invoice {
        Some(next_number(db, "invoice").await?)
    } else {
        None
    };
    if !invoice {
        sqlx::query!(
            "update booking set paper_needed = true where id = $1",
            booking
        )
        .execute(&mut *db)
        .await?;
    }
    let b = sqlx::query!(
        "select listed, before_vat, discount, vat, total, discount_kind from booking where id = $1",
        booking
    )
    .fetch_one(&mut *db)
    .await?;
    let kind = b.discount_kind.as_deref().and_then(|k| k.parse().ok());
    let amounts = rules::amounts(b.listed, kind);
    let kind = if invoice {
        "invoice"
    } else {
        "payment_receipt"
    };
    write(
        db,
        now,
        Document {
            kind,
            number,
            booking,
            corrects: None,
            reason: None,
            amounts: &amounts,
        },
    )
    .await
}

/// Lowers or cancels the invoice of a booking by the amounts that go back. None when the booking has no invoice
/// yet, because it was sold before the permit.
pub async fn credit_memo(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    back: &Amounts,
    reason: &str,
) -> Result<Option<Issued>, Problem> {
    let invoice = sqlx::query_scalar!(
        "select id from sales_document where booking_id = $1 and kind = 'invoice' order by number desc limit 1",
        booking
    )
    .fetch_optional(&mut *db)
    .await?;
    let Some(invoice) = invoice else {
        return Ok(None);
    };
    let number = Some(next_number(db, "credit_memo").await?);
    let document = Document {
        kind: "credit_memo",
        number,
        booking,
        corrects: Some(invoice),
        reason: Some(reason),
        amounts: back,
    };
    write(db, now, document).await.map(Some)
}

/// No gap and no number twice: the row stays locked until the commit, and a failed step gives the number back.
async fn next_number(db: &mut PgConnection, kind: &str) -> Result<i32, Problem> {
    sqlx::query_scalar!(
        "update number_series set last_number = last_number + 1 where kind = $1 returning last_number",
        kind
    )
    .fetch_one(db)
    .await
    .map_err(|e| {
        if broke_rule(&e, "number_series_range") {
            return Problem::conflict("numbers_used_up", "The number range of the BIR certificate is used up.");
        }
        e.into()
    })
}

struct Document<'a> {
    kind: &'static str,
    number: Option<i32>,
    booking: Uuid,
    corrects: Option<Uuid>,
    reason: Option<&'a str>,
    amounts: &'a Amounts,
}

async fn write(db: &mut PgConnection, now: Timestamp, d: Document<'_>) -> Result<Issued, Problem> {
    let id = Uuid::now_v7();
    // TODO(sales): content is the whole `papers::Paper`, so that the PDF never depends on anything else.
    sqlx::query!(
        "insert into sales_document (id, kind, number, booking_id, payment_id, corrects, reason, issued_at, issued_on,
           paper_number, paper_date, buyer_name, buyer_address, buyer_tin, discount_kind, discount_id_number,
           listed, before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content)
         select $1, $2, $3, b.id, p.id, $5, $6, $7, $8, b.paper_number, b.paper_date, coalesce(b.company_name, b.name),
           b.company_address, b.company_tin, b.discount_kind, b.discount_id_number, $9, $10, $11, $12, $13, $14, $15, $16
         from booking b left join payment p on p.booking_id = b.id and p.purpose = 'booking' where b.id = $4",
        id,
        d.kind,
        d.number,
        d.booking,
        d.corrects,
        d.reason,
        now.to_sqlx(),
        rules::day_of(now).to_sqlx(),
        d.amounts.listed,
        d.amounts.before_vat,
        d.amounts.discount,
        d.amounts.vat,
        d.amounts.total,
        d.amounts.vatable_sales,
        d.amounts.vat_exempt_sales,
        json!({}),
    )
    .execute(db)
    .await?;
    Ok(Issued {
        id,
        number: d.number,
    })
}

/// Makes the PDF of every document that has none yet.
pub async fn make_files(_app: &App) -> Result<(), Problem> {
    Ok(())
}
