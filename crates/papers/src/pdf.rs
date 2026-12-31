use std::sync::LazyLock;

use jiff::tz::TimeZone;
use serde_json::{Value, json};
use typst::foundations::{Datetime, Dict, IntoValue};
use typst_as_lib::{TypstEngine, TypstTemplateMainFile};
use typst_pdf::{PdfOptions, Timestamp};

use crate::{List, Money, Paper, PaperError, PaperKind};

/// Montserrat and Newsreader, cut from the variable fonts at github.com/google/fonts. Both hold the ₱.
static FONTS: [&[u8]; 3] = [
    include_bytes!("../fonts/Montserrat-Regular.ttf"),
    include_bytes!("../fonts/Montserrat-SemiBold.ttf"),
    include_bytes!("../fonts/Newsreader-Medium.ttf"),
];

type Engine = TypstEngine<TypstTemplateMainFile>;

static PAPER: LazyLock<Engine> = LazyLock::new(|| engine(include_str!("paper.typ")));
static LIST: LazyLock<Engine> = LazyLock::new(|| engine(include_str!("list.typ")));

fn engine(page: &'static str) -> Engine {
    TypstEngine::builder().main_file(page).fonts(FONTS).build()
}

/// Lays the paper out on A4 and returns the PDF file. The same input gives the same bytes.
pub fn pdf(paper: &Paper) -> Result<Vec<u8>, PaperError> {
    check(paper)?;
    laid_out(&PAPER, &view(paper), paper.made_at)
}

/// Lays a list out on as many pages as it needs.
pub fn list_pdf(list: &List) -> Result<Vec<u8>, PaperError> {
    laid_out(&LIST, &json!(list), list.made_at)
}

fn laid_out(engine: &Engine, view: &Value, at: jiff::Timestamp) -> Result<Vec<u8>, PaperError> {
    // The data goes in as one JSON value, so nothing in it can be read as markup.
    let inputs = Dict::from_iter([("paper".into(), view.to_string().into_value())]);
    let page = engine
        .compile_with_input(inputs)
        .output
        .map_err(|e| PaperError::Layout(e.to_string()))?;
    let options = PdfOptions {
        timestamp: made_at(at),
        ..Default::default()
    };
    typst_pdf::pdf(&page, &options).map_err(|e| PaperError::Layout(format!("{e:?}")))
}

/// What `pdf` refuses to print. Ask before a paper is saved for good.
pub fn check(paper: &Paper) -> Result<(), PaperError> {
    let receipt = paper.kind == PaperKind::PaymentReceipt;
    if receipt && paper.number.is_some() {
        return Err(PaperError::NumberOnReceipt);
    }
    if !receipt && !paper.sample {
        if paper.number.is_none() {
            return Err(PaperError::Missing("a number"));
        }
        if paper.approvals.is_none() {
            return Err(PaperError::Missing("certificate and permit numbers"));
        }
    }
    if paper.kind == PaperKind::CreditMemo && paper.corrects.is_none() {
        return Err(PaperError::Missing("the invoice it corrects"));
    }
    if paper.lines.is_empty() {
        return Err(PaperError::Missing("at least one line"));
    }
    let less = less(paper);
    let whole_centavos = [paper.before_vat, less, paper.vat, paper.total]
        .iter()
        .all(|a| *a >= Money::ZERO && a.round_dp(2) == *a);
    if !whole_centavos || paper.before_vat - less + paper.vat != paper.total {
        return Err(PaperError::Amounts);
    }
    Ok(())
}

fn less(paper: &Paper) -> Money {
    paper.discount.as_ref().map_or(Money::ZERO, |d| d.amount)
}

fn made_at(at: jiff::Timestamp) -> Option<Timestamp> {
    let t = TimeZone::UTC.to_datetime(at);
    Datetime::from_ymd_hms(
        t.year().into(),
        t.month() as u8,
        t.day() as u8,
        t.hour() as u8,
        t.minute() as u8,
        t.second() as u8,
    )
    .map(Timestamp::new_utc)
}

/// Every text of the page in its place; `paper.typ` only sets them.
fn view(paper: &Paper) -> Value {
    let kind = match paper.kind {
        PaperKind::Invoice => "Invoice",
        PaperKind::CreditMemo => "Credit memo",
        PaperKind::PaymentReceipt => "Payment receipt",
    };
    let receipt = paper.kind == PaperKind::PaymentReceipt;
    let number = (!receipt).then(|| or_sample(paper, paper.number.as_deref().unwrap_or_default()));
    let lines: Vec<Value> = paper
        .lines
        .iter()
        .map(|line| {
            json!({
                "text": line.text,
                "hours": line.hours.to_string(),
                "price": peso(line.price),
                "amount": peso(line.amount),
            })
        })
        .collect();
    json!({
        "title": number.map_or(kind.to_owned(), |n| format!("{kind} {n}")),
        "kind": kind,
        "number": number,
        "date": paper.date,
        "seller": paper.seller,
        "warning": receipt.then_some("THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX"),
        "reprint": paper.reprint,
        "sample": paper.sample,
        "notes": notes(paper),
        "lines": lines,
        "amounts": amounts(paper),
        "total": peso(paper.total),
        "details": details(paper),
        "approvals": approvals(paper),
    })
}

/// A sample never shows a real number, whatever it is given.
fn or_sample<'a>(paper: &Paper, number: &'a str) -> &'a str {
    if paper.sample { "SAMPLE" } else { number }
}

/// What stands above the lines: what the paper refers to, and the buyer.
fn notes(paper: &Paper) -> Vec<Value> {
    let mut notes = Vec::new();
    if let Some(c) = &paper.corrects {
        let rows = [
            format!("Invoice {} of {}", or_sample(paper, &c.number), c.date),
            format!("Reason: {}", c.reason),
        ];
        notes.push(json!({ "title": "Corrects", "rows": rows }));
    }
    if let Some(p) = &paper.paper_invoice {
        let number = or_sample(paper, &p.number);
        let rows = [format!("Paper invoice {number} of {}", p.date)];
        notes.push(json!({ "title": "First written on paper", "rows": rows }));
    }
    let mut buyer = vec![paper.buyer.name.clone()];
    if let Some(company) = &paper.buyer.company {
        buyer.extend([
            company.name.clone(),
            company.address.clone(),
            format!("TIN {}", company.tin),
        ]);
    }
    notes.push(json!({ "title": "Buyer", "rows": buyer }));
    notes
}

fn amounts(paper: &Paper) -> [(&'static str, String); 6] {
    let less = less(paper);
    let net = paper.before_vat - less;
    let (with_vat, free) = match &paper.discount {
        Some(d) if d.vat_exempt => (Money::ZERO, net),
        _ => (net, Money::ZERO),
    };
    let discount = match paper.discount {
        Some(_) => "Less 20% discount",
        None => "Discount",
    };
    [
        ("Price before VAT", peso(paper.before_vat)),
        (discount, peso(less)),
        ("Sales with VAT", peso(with_vat)),
        ("Sales free of VAT", peso(free)),
        ("Zero-rated sales", peso(Money::ZERO)),
        ("VAT, 12%", peso(paper.vat)),
    ]
}

/// What stands below the total: why it is lower, and how it was paid.
fn details(paper: &Paper) -> Vec<Value> {
    let mut details = Vec::new();
    if let Some(d) = &paper.discount {
        let mut rows = vec![
            format!("{}, ID number {}", d.card, d.id_number),
            format!("20% off the price before VAT: {}", peso(d.amount)),
        ];
        if d.vat_exempt {
            rows.push("VAT-exempt: this sale is free of VAT.".into());
        }
        details.push(json!({ "title": "Discount", "rows": rows }));
    }
    if !paper.payments.is_empty() {
        let rows: Vec<String> = paper
            .payments
            .iter()
            .map(|p| {
                let paid = format!("{} by {}, {}", peso(p.amount), p.method, p.date);
                match &p.reference {
                    Some(reference) => format!("{paid}, reference number {reference}"),
                    None => paid,
                }
            })
            .collect();
        details.push(json!({ "title": "Payment received", "rows": rows }));
    }
    details
}

fn approvals(paper: &Paper) -> Option<Vec<String>> {
    if paper.kind == PaperKind::PaymentReceipt {
        return None;
    }
    if paper.sample {
        let later = "The certificate number with its date and number range, and the permit number, \
                     stand here once they are issued.";
        return Some(vec![later.into()]);
    }
    paper.approvals.as_ref().map(|a| {
        vec![
            format!(
                "Certificate number {} of {}, numbers {}.",
                a.certificate, a.certificate_date, a.number_range
            ),
            format!("Permit number {}.", a.permit),
        ]
    })
}

/// "₱1,071.43"
fn peso(amount: Money) -> String {
    let text = format!("{amount:.2}");
    let (pesos, centavos) = text.split_at(text.len() - 3);
    let mut out = String::from("₱");
    for (i, digit) in pesos.chars().enumerate() {
        if i > 0 && (pesos.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out + centavos
}
