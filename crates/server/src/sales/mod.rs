//! Invoices, credit memos, payment receipts, totals and lists.
//!
//! `issue` writes documents, `files` makes their PDFs.

use axum::http::Method;

use crate::routes::{Routes, Who};

mod files;
mod issue;
#[cfg(test)]
mod tests;

pub use files::{file_name, make_files, pdf, pdf_answer};
pub use issue::{Issued, credit_memo, paper_for_sale};

pub fn routes(routes: Routes) -> Routes {
    routes.on(
        Who::Staff,
        Method::GET,
        "/api/staff/documents/{id}",
        files::reprint,
    )
}
