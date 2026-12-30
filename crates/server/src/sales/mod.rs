//! Invoices, credit memos, payment receipts, totals and lists.
//!
//! `issue` writes documents, `files` makes their PDFs, `correct` replaces an invoice with a wrong name. `by_hand`
//! is about invoices on paper, `bir` about the two approvals. `totals` and `success` count.

use axum::extract::State;
use axum::http::Method;
use papers::PaperKind;

use crate::App;
use crate::routes::{Routes, Who};

mod bir;
mod by_hand;
mod correct;
mod files;
mod issue;
mod success;
#[cfg(test)]
mod tests;
mod totals;

pub use files::{file_name, make_files, pdf, pdf_answer};
pub use issue::{Issued, credit_memo, paper_for_sale};

pub fn routes(routes: Routes) -> Routes {
    let routes = routes
        .on(
            Who::Staff,
            Method::GET,
            "/api/staff/documents/{id}",
            files::reprint,
        )
        .on(
            Who::Staff,
            Method::GET,
            "/api/staff/paper-missing",
            by_hand::missing,
        )
        .on(
            Who::Staff,
            Method::POST,
            "/api/staff/bookings/{code}/paper-number",
            by_hand::number,
        )
        .on(
            Who::Owner,
            Method::POST,
            "/api/staff/bookings/{code}/correct-invoice",
            correct::invoice,
        )
        .on(
            Who::Staff,
            Method::GET,
            "/api/staff/money/{day}",
            totals::show,
        )
        .on(Who::Owner, Method::GET, "/api/staff/success", success::show)
        .on(Who::Owner, Method::GET, "/api/staff/bir", bir::show)
        .on(
            Who::OwnerWithCode,
            Method::PUT,
            "/api/staff/bir",
            bir::change,
        );
    let samples = [
        ("/api/staff/bir/samples/invoice.pdf", PaperKind::Invoice),
        (
            "/api/staff/bir/samples/credit-memo.pdf",
            PaperKind::CreditMemo,
        ),
        (
            "/api/staff/bir/samples/payment-receipt.pdf",
            PaperKind::PaymentReceipt,
        ),
    ];
    samples.into_iter().fold(routes, |routes, (path, kind)| {
        let sample = move |State(app): State<App>| bir::sample(app, kind);
        routes.on(Who::Owner, Method::GET, path, sample)
    })
}
