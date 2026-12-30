//! The private page of one booking. Whoever has the link may see it, so everything here belongs to that one booking.

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use jiff::Timestamp;
use rules::{Amounts, Money, RejectReason};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::auth::Linked;
use crate::bookings::{self, DocumentLine, Slot};
use crate::error::At;
use crate::venue::{self, PaymentAccount};
use crate::{App, Problem, sales};

/// `PlayerBooking` in web/src/lib/api.ts.
#[derive(Serialize)]
pub struct PlayerBooking {
    now: Timestamp,
    code: String,
    state: String,
    slot: Slot,
    name: String,
    amounts: Amounts,
    discount_kind: Option<String>,
    hold_ends_at: Option<Timestamp>,
    takes_proof: bool,
    closed_by_venue: bool,
    accounts: Vec<PaymentAccount>,
    proof: Option<Proof>,
    reject_reason: Option<String>,
    to_settle: Option<Money>,
    documents: Vec<DocumentLine>,
    has_qr: bool,
}

#[derive(Serialize)]
struct Proof {
    method: String,
    reference_number: Option<String>,
    sent_at: Timestamp,
}

pub async fn booking(
    State(app): State<App>,
    Extension(Linked(id)): Extension<Linked>,
) -> Result<Json<PlayerBooking>, Problem> {
    let mut db = app.db.acquire().await?;
    Ok(Json(player_booking(&mut db, app.clock.now(), id).await?))
}

/// What the player sees at this moment. The page asks for it every few seconds, so it only reads, and every question
/// goes through an index.
pub async fn player_booking(
    db: &mut PgConnection,
    now: Timestamp,
    id: Uuid,
) -> Result<PlayerBooking, Problem> {
    let lines = bookings::lines(db, &[id]).await?;
    let line = lines.into_iter().next().ok_or_else(Problem::not_found)?;
    let more = sqlx::query!(
        r#"select b.listed, b.discount_kind, b.hold_ends_at, b.closed_by_venue, p.method as "method?",
             p.reference_number, p.sent_at as "sent_at?", p.reject_reason, p.note,
             (select sum(s.amount) from to_settle s where s.booking_id = b.id and s.closed_at is null) as to_settle
           from booking b left join payment p on p.booking_id = b.id and p.purpose = 'booking'
           where b.id = $1"#,
        id
    )
    .fetch_one(&mut *db)
    .await?;
    let ends_at = more.hold_ends_at.map(|t| t.to_jiff());
    // The 15 minutes are over when the clock says so, not when somebody has tidied up.
    let is_over = line.state == "held" && ends_at.is_some_and(|end| end <= now);
    let state = if is_over {
        "ran_out".to_owned()
    } else {
        line.state
    };
    let takes_proof = matches!(state.as_str(), "held" | "ran_out");
    let accounts = if takes_proof {
        venue::accounts(db).await?
    } else {
        Vec::new()
    };
    let kind = more.discount_kind.as_deref().and_then(|k| k.parse().ok());
    let reason = more.reject_reason.as_deref();
    let reason: Option<RejectReason> = reason.and_then(|r| r.parse().ok());
    let proof = more.method.zip(more.sent_at);
    Ok(PlayerBooking {
        now,
        code: line.code,
        slot: line.slot,
        name: line.name,
        amounts: rules::amounts(more.listed, kind),
        hold_ends_at: ends_at.filter(|_| state == "held"),
        takes_proof,
        closed_by_venue: more.closed_by_venue,
        accounts,
        reject_reason: reason
            .filter(|_| state == "rejected")
            .map(|r| r.sentence(more.note.as_deref()).to_owned()),
        proof: proof.map(|(method, sent_at)| Proof {
            method,
            reference_number: more.reference_number,
            sent_at: sent_at.to_jiff(),
        }),
        to_settle: more.to_settle.filter(|_| state == "no_court"),
        documents: bookings::documents(db, id).await?,
        has_qr: state == "confirmed",
        discount_kind: more.discount_kind,
        state,
    })
}

/// The PDF of an invoice, credit memo or payment receipt of this booking.
pub async fn document(
    State(app): State<App>,
    Extension(Linked(booking)): Extension<Linked>,
    At(id): At<Uuid>,
) -> Result<impl IntoResponse, Problem> {
    let row = sqlx::query!(
        r#"select d.kind as "kind!", d.number as "number?", f.pdf as "pdf?"
           from sales_document d left join document_file f on f.document_id = d.id where d.id = $1 and d.booking_id = $2"#,
        id,
        booking
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Problem::not_found)?;
    let pdf = row.pdf.ok_or_else(|| {
        let message = "This paper is being printed. Please try again in a minute.";
        Problem::new(StatusCode::NOT_FOUND, "not_ready", message)
    })?;
    let name = sales::file_name(&row.kind, row.number);
    Ok(sales::pdf_answer(&name, pdf))
}

/// The code for the door, as long as the booking is confirmed.
pub async fn qr(
    State(app): State<App>,
    Extension(Linked(booking)): Extension<Linked>,
) -> Result<impl IntoResponse, Problem> {
    let token = sqlx::query_scalar!(
        "select d.token from door_code d join booking b on b.id = d.booking_id
         where b.id = $1 and b.state = 'confirmed' and d.replaced_at is null",
        booking
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Problem::not_found)?;
    Ok((
        [(header::CONTENT_TYPE, "image/png")],
        papers::qr_png(&token),
    ))
}
