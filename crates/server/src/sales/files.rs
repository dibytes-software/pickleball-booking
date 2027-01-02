//! The PDF of every document. Only `make_files` saves one; everyone else reads it, or gets a fresh drawing.

use std::sync::PoisonError;

use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use jiff::ToSpan;
use jiff_sqlx::ToSqlx;
use papers::{Paper, PaperError};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::At;
use crate::{App, Problem};

/// Documents that are read into memory at a time.
const BATCH: i64 = 20;

/// Makes the PDF of every document that has none yet, oldest first.
///
/// The first time after a start it looks at all documents. After that only at those from the day before the last look
/// on, because this runs every 2 seconds. So one that cannot be drawn is tried for a day, and again at the next start.
pub async fn make_files(app: &App) -> Result<(), Problem> {
    let today = rules::day_of(app.clock.now());
    let looked_at = || {
        app.files_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    };
    // The earlier one, so that a clock that is set back leaves no document out.
    let yesterday = today.saturating_sub(1.day());
    let since = yesterday.min(*looked_at());
    let mut after = Uuid::nil();
    loop {
        let waiting = sqlx::query!(
            "select d.id, d.content from sales_document d
             where d.id > $1 and d.issued_on >= $3
               and not exists (select from document_file f where f.document_id = d.id)
             order by d.id limit $2",
            after,
            BATCH,
            since.to_sqlx()
        )
        .fetch_all(&app.db)
        .await?;
        let Some(last) = waiting.last() else {
            *looked_at() = yesterday;
            return Ok(());
        };
        after = last.id;
        for document in waiting {
            // One that cannot be drawn must not hold up the others.
            match draw(document.id, document.content, false).await {
                Ok(pdf) => save(app, document.id, &pdf).await?,
                Err(_) => tracing::error!(document = %document.id, "this paper has no file"),
            }
        }
    }
}

/// Two copies of the app may draw the same paper during an update. Both files are the same, the first one stays.
async fn save(app: &App, document: Uuid, pdf: &[u8]) -> Result<(), Problem> {
    sqlx::query!(
        "insert into document_file (document_id, pdf, sha256, made_at) values ($1, $2, $3, $4) on conflict do nothing",
        document,
        pdf,
        Sha256::digest(pdf).to_vec(),
        app.clock.now().to_sqlx(),
    )
    .execute(&app.db)
    .await?;
    Ok(())
}

/// The PDF of a document. With `reprint` it is drawn anew and says REPRINT. Without, it is the saved file, or the
/// same bytes drawn on the spot when the worker has not come round yet.
pub async fn pdf(app: &App, document: Uuid, reprint: bool) -> Result<Vec<u8>, Problem> {
    let row = sqlx::query!(
        r#"select d.content, f.pdf as "pdf?" from sales_document d
           left join document_file f on f.document_id = d.id and not $2 where d.id = $1"#,
        document,
        reprint
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Problem::not_found)?;
    match row.pdf {
        Some(pdf) => Ok(pdf),
        None => draw(document, row.content, reprint).await,
    }
}

/// Laying out a page takes the processor for a while, so it stays away from the threads that answer requests.
async fn draw(document: Uuid, content: Value, reprint: bool) -> Result<Vec<u8>, Problem> {
    let drawn = tokio::task::spawn_blocking(move || {
        let paper: Paper = serde_json::from_value(content).map_err(|_| "content".to_owned())?;
        papers::drawn(&Paper { reprint, ..paper }).map_err(|e| match e {
            // The words of the layout engine may quote the page.
            PaperError::Layout(_) => "layout".to_owned(),
            other => other.to_string(),
        })
    });
    let drawn = drawn.await.unwrap_or_else(|_| Err("panic".to_owned()));
    let (pdf, gap) = drawn.map_err(|why| Problem::broken(&format!("paper: {why}")))?;
    if gap {
        tracing::warn!(%document, "a letter on this paper has no shape in our fonts");
    }
    Ok(pdf)
}

/// A name for the file, such as "invoice-000042.pdf", "credit-memo-000001.pdf" or "payment-receipt.pdf".
pub fn file_name(kind: &str, number: Option<i32>) -> String {
    let kind = kind.replace('_', "-");
    match number {
        Some(n) => format!("{kind}-{n:06}.pdf"),
        None => format!("{kind}.pdf"),
    }
}

/// A PDF that the browser shows, and saves under this name.
pub fn pdf_answer(name: &str, pdf: Vec<u8>) -> Response {
    let shown = format!("inline; filename=\"{name}\"");
    (
        [
            (header::CONTENT_TYPE, "application/pdf".to_owned()),
            (header::CONTENT_DISPOSITION, shown),
        ],
        pdf,
    )
        .into_response()
}

/// GET /api/staff/documents/{id}. A copy that staff print always says REPRINT.
pub(super) async fn reprint(State(app): State<App>, At(id): At<Uuid>) -> Result<Response, Problem> {
    let d = sqlx::query!("select kind, number from sales_document where id = $1", id)
        .fetch_optional(&app.db)
        .await?
        .ok_or_else(Problem::not_found)?;
    let pdf = pdf(&app, id, true).await?;
    Ok(pdf_answer(&file_name(&d.kind, d.number), pdf))
}
