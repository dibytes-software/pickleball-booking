//! Invoices, credit memos, payment receipts and lists as PDF, and QR codes.
//!
//! Everything is printed as given: the caller works out amounts and writes dates the way people read them.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

mod pdf;
mod qr;

pub use pdf::{check, list_pdf, pdf};
pub use qr::qr_png;
pub use rust_decimal::Decimal as Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperKind {
    Invoice,
    CreditMemo,
    PaymentReceipt,
}

/// One paper with everything that "What the invoice shows" in requirements.md lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paper {
    pub kind: PaperKind,
    /// The number in its own series, "000042". A payment receipt has none, a sample never shows it.
    pub number: Option<String>,
    /// "2 March 2027"
    pub date: String,
    /// Only written into the file's properties, so that the same paper always gives the same bytes.
    pub made_at: Timestamp,
    pub seller: Seller,
    pub buyer: Buyer,
    pub lines: Vec<Line>,
    /// The price before VAT and before the discount.
    pub before_vat: Money,
    pub discount: Option<Discount>,
    pub vat: Money,
    /// `before_vat` minus the discount plus `vat`; anything else is refused.
    pub total: Money,
    /// Money received, empty on a credit memo. More than one if the player paid in parts.
    pub payments: Vec<Payment>,
    /// Needed on invoices and credit memos, except samples.
    pub approvals: Option<Approvals>,
    /// The invoice written by hand during an outage.
    pub paper_invoice: Option<PaperInvoice>,
    /// Needed on credit memos.
    pub corrects: Option<Corrects>,
    /// Prints SAMPLE across the page and no number.
    pub sample: bool,
    /// Prints REPRINT, for every copy after the first.
    pub reprint: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seller {
    pub registered_name: String,
    pub trade_name: String,
    /// With the branch code, "123-456-789-00000". "VAT Reg TIN" is printed in front of it.
    pub tin: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buyer {
    pub name: String,
    pub company: Option<Company>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    pub name: String,
    pub address: String,
    pub tin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Court, date and hours: "Court 2, Wed 3 March 2027, 7 to 8 PM"
    pub text: String,
    pub hours: u32,
    pub price: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discount {
    /// "Senior citizen", "PWD", "National athlete", …
    pub card: String,
    pub id_number: String,
    /// The 20%, as a positive amount.
    pub amount: Money,
    pub vat_exempt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    /// "GCash", "Cash"
    pub method: String,
    pub date: String,
    pub reference: Option<String>,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approvals {
    pub certificate: String,
    pub certificate_date: String,
    /// "000001 to 100000"
    pub number_range: String,
    pub permit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperInvoice {
    pub number: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Corrects {
    pub number: String,
    pub date: String,
    pub reason: String,
}

/// A list on A4, lying on its side. The heading stands on every page, with the number of the page.
#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub seller: Seller,
    /// "Sales list, 1 March 2027 to 31 March 2027"
    pub title: String,
    /// Only written into the file's properties.
    pub made_at: Timestamp,
    /// The name of each column, and its share of the width.
    pub columns: Vec<(String, u32)>,
    pub rows: Vec<Vec<String>>,
    /// One for each column, empty where nothing can be added up.
    pub totals: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum PaperError {
    #[error("this paper needs {0}")]
    Missing(&'static str),
    #[error("a payment receipt never carries an invoice number")]
    NumberOnReceipt,
    #[error("the amounts do not add up to the total")]
    Amounts,
    #[error("the page could not be laid out: {0}")]
    Layout(String),
}
