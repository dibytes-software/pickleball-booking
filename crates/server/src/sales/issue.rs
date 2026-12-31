//! Writing an invoice, a payment receipt or a credit memo, inside the transaction of the change that needs it.
//!
//! `sales_document.content` holds the whole printed page, so that a paper can be printed again in ten years from its
//! own row alone.

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use papers::{
    Approvals, Buyer, Company, Corrects, Discount, Line, Paper, PaperInvoice, PaperKind, Payment,
    Seller,
};
use rules::{Amounts, DiscountKind, Money, PaymentMethod, RefundProblem, words};
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

use crate::Problem;
use crate::error::broke_rule;

/// A document that was just written, inside the transaction of the change that needs it.
#[derive(Clone, Copy, Debug)]
pub struct Issued {
    pub id: Uuid,
    /// Payment receipts have none.
    pub number: Option<i32>,
}

/// The paper for a booking that was just confirmed and paid (approval, walk-in):
/// an invoice once the permit is in, before that a payment receipt, and the booking waits for a paper number.
/// Call it after the booking has its final amounts and the payment its decision, and before writing the log.
/// An invoice that is still valid has to be cancelled with `credit_memo` first.
pub async fn paper_for_sale(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
) -> Result<Issued, Problem> {
    let b = sqlx::query!(
        "select listed, before_vat, discount, vat, total, discount_kind from booking where id = $1",
        booking
    )
    .fetch_one(&mut *db)
    .await?;
    let zero = Money::new(0, 2);
    let net = b.before_vat - b.discount;
    let vat_free = is_vat_free(b.discount_kind.as_deref());
    let amounts = Amounts {
        listed: b.listed,
        before_vat: b.before_vat,
        discount: b.discount,
        vat: b.vat,
        total: b.total,
        vatable_sales: if vat_free { zero } else { net },
        vat_exempt_sales: if vat_free { net } else { zero },
    };
    sale(db, now, booking, amounts).await
}

/// Lowers or cancels the invoice of a booking that is valid now, by the amounts that go back. None when there is no
/// such invoice, because the booking was sold before the permit or its invoice was already cancelled.
pub async fn credit_memo(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    back: &Amounts,
    reason: &str,
) -> Result<Option<Issued>, Problem> {
    let Some(invoice) = valid_invoice(db, booking).await? else {
        return Ok(None);
    };
    if back.total > invoice.left.total {
        let message = RefundProblem::TooMuch.to_string();
        return Err(Problem::refused("too_much", message));
    }
    let venue = venue(db).await?;
    let lines = lines_given_back(db, booking, &invoice, back.listed).await?;
    let next = next_number(db, now, PaperKind::CreditMemo).await?;
    let now = next.at;
    let sold = invoice.paper;
    let paper = Paper {
        number: Some(six_digits(next.number)),
        discount: sold.discount.map(|d| Discount {
            amount: back.discount,
            ..d
        }),
        approvals: venue.approvals(&next),
        corrects: Some(Corrects {
            number: six_digits(invoice.number),
            date: sold.date,
            reason: reason.to_owned(),
        }),
        ..page(
            PaperKind::CreditMemo,
            now,
            venue.seller,
            sold.buyer,
            lines,
            back,
        )
    };
    let document = Document {
        booking,
        number: Some(next.number),
        corrects: Some(invoice.id),
        discount_kind: invoice.discount_kind,
        paper_invoice: None,
        amounts: *back,
        paper,
    };
    write(db, now, document).await.map(Some)
}

/// The invoice or payment receipt over these amounts, with the booking's name, hours and payments as they are now.
pub async fn sale(
    db: &mut PgConnection,
    now: Timestamp,
    booking: Uuid,
    amounts: Amounts,
) -> Result<Issued, Problem> {
    if valid_invoice(db, booking).await?.is_some() {
        return Err(Problem::broken("a second invoice for one sale"));
    }
    let venue = venue(db).await?;
    let is_invoice = rules::makes_invoice(venue.invoices_since, now);
    let sold = sold(db, booking, is_invoice, amounts.discount).await?;
    let lines = lines_sold(db, booking, amounts.listed).await?;
    let payments = payments(db, booking).await?;
    let (kind, next) = if is_invoice {
        let next = next_number(db, now, PaperKind::Invoice).await?;
        (PaperKind::Invoice, Some(next))
    } else {
        (PaperKind::PaymentReceipt, None)
    };
    let now = next.as_ref().map_or(now, |next| next.at);
    let paper = Paper {
        number: next.as_ref().map(|n| six_digits(n.number)),
        discount: sold.discount,
        payments,
        approvals: next.as_ref().and_then(|n| venue.approvals(n)),
        paper_invoice: sold
            .paper_invoice
            .as_ref()
            .map(|(number, date)| PaperInvoice {
                number: number.clone(),
                date: words::long_date(*date),
            }),
        ..page(kind, now, venue.seller, sold.buyer, lines, &amounts)
    };
    let document = Document {
        booking,
        number: next.map(|n| n.number),
        corrects: None,
        discount_kind: sold.discount_kind,
        paper_invoice: sold.paper_invoice,
        amounts,
        paper,
    };
    write(db, now, document).await
}

/// What the booking says about its buyer.
struct Sold {
    buyer: Buyer,
    discount_kind: Option<String>,
    discount: Option<Discount>,
    /// Number and date of the invoice written by hand. Only an emailed invoice cites it.
    paper_invoice: Option<(String, Date)>,
}

/// Also notes whether the booking now waits for a paper number: an emailed invoice ends that wait.
async fn sold(
    db: &mut PgConnection,
    booking: Uuid,
    is_invoice: bool,
    discount: Money,
) -> Result<Sold, Problem> {
    let b = sqlx::query!(
        "update booking set paper_needed = $2 where id = $1
         returning name, company_name, company_address, company_tin, discount_kind, discount_id_number,
           paper_number, paper_date",
        booking,
        !is_invoice,
    )
    .fetch_one(db)
    .await?;
    let company = match (b.company_name, b.company_address, b.company_tin) {
        (Some(name), Some(address), Some(tin)) => Some(Company {
            name,
            address,
            tin: words::tin(&tin),
        }),
        _ => None,
    };
    let paper_invoice = b.paper_number.zip(b.paper_date).filter(|_| is_invoice);
    Ok(Sold {
        buyer: Buyer {
            name: b.name,
            company,
        },
        discount: b.discount_kind.as_deref().map(|kind| Discount {
            card: card(kind).to_owned(),
            id_number: b.discount_id_number.unwrap_or_default(),
            amount: discount,
            vat_exempt: is_vat_free(Some(kind)),
        }),
        discount_kind: b.discount_kind,
        paper_invoice: paper_invoice.map(|(number, date)| (number, date.to_jiff())),
    })
}

/// What every paper has. The rest is empty until the caller fills it in.
pub(super) fn page(
    kind: PaperKind,
    now: Timestamp,
    seller: Seller,
    buyer: Buyer,
    lines: Vec<Line>,
    amounts: &Amounts,
) -> Paper {
    Paper {
        kind,
        number: None,
        date: words::long_date(rules::day_of(now)),
        made_at: now,
        seller,
        buyer,
        lines,
        before_vat: amounts.before_vat,
        discount: None,
        vat: amounts.vat,
        total: amounts.total,
        payments: Vec::new(),
        approvals: None,
        paper_invoice: None,
        corrects: None,
        sample: false,
        reprint: false,
    }
}

/// An invoice that credit memos have not cancelled in full.
pub(super) struct Invoice {
    pub id: Uuid,
    pub number: i32,
    /// What is left of it after the credit memos so far.
    pub left: Amounts,
    pub paper: Paper,
    discount_kind: Option<String>,
    /// The lines of each credit memo so far.
    given_back: Vec<Vec<Line>>,
}

/// The one invoice of a booking that counts now. The caller has locked the booking.
pub(super) async fn valid_invoice(
    db: &mut PgConnection,
    booking: Uuid,
) -> Result<Option<Invoice>, Problem> {
    let rows = sqlx::query!(
        r#"select id, number as "number!", corrects, discount_kind, listed, before_vat, discount, vat, total,
             vatable_sales, vat_exempt_sales, content as "paper: Json<Paper>"
           from sales_document where booking_id = $1 and kind <> 'payment_receipt' order by number"#,
        booking
    )
    .fetch_all(db)
    .await?;
    let (memos, invoices): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|r| {
            let amounts = Amounts {
                listed: r.listed,
                before_vat: r.before_vat,
                discount: r.discount,
                vat: r.vat,
                total: r.total,
                vatable_sales: r.vatable_sales,
                vat_exempt_sales: r.vat_exempt_sales,
            };
            (
                r.corrects,
                amounts,
                r.id,
                r.number,
                r.discount_kind,
                r.paper.0,
            )
        })
        .partition(|(corrects, ..)| corrects.is_some());
    let still_valid = invoices
        .into_iter()
        .rev()
        .map(|(_, amounts, id, number, discount_kind, paper)| {
            let its_memos = || {
                memos
                    .iter()
                    .filter(move |(corrects, ..)| *corrects == Some(id))
            };
            Invoice {
                id,
                number,
                left: its_memos().fold(amounts, |left, (_, back, ..)| minus(&left, back)),
                paper,
                discount_kind,
                given_back: its_memos().map(|(.., memo)| memo.lines.clone()).collect(),
            }
        })
        .find(|invoice| invoice.left.total > Money::ZERO);
    Ok(still_valid)
}

fn minus(a: &Amounts, b: &Amounts) -> Amounts {
    Amounts {
        listed: a.listed - b.listed,
        before_vat: a.before_vat - b.before_vat,
        discount: a.discount - b.discount,
        vat: a.vat - b.vat,
        total: a.total - b.total,
        vatable_sales: a.vatable_sales - b.vatable_sales,
        vat_exempt_sales: a.vat_exempt_sales - b.vat_exempt_sales,
    }
}

fn is_vat_free(discount_kind: Option<&str>) -> bool {
    discount_kind.is_some_and(|k| k.parse::<DiscountKind>().is_ok_and(|k| k.vat_free()))
}

/// The kind of card in words.
pub(super) fn card(discount_kind: &str) -> &str {
    discount_kind
        .parse()
        .map_or(discount_kind, |k: DiscountKind| k.label())
}

/// "GCash" for "gcash".
pub(super) fn method(word: &str) -> &str {
    word.parse().map_or(word, |m: PaymentMethod| m.label())
}

pub(super) fn six_digits(number: i32) -> String {
    format!("{number:06}")
}

struct Venue {
    seller: Seller,
    invoices_since: Option<Timestamp>,
    /// Certificate number with its date, and permit number.
    numbers: Option<(String, Date, String)>,
}

impl Venue {
    fn approvals(&self, next: &Next) -> Option<Approvals> {
        let (certificate, date, permit) = self.numbers.clone()?;
        Some(Approvals {
            certificate,
            certificate_date: words::long_date(date),
            number_range: next.range.clone(),
            permit,
        })
    }
}

/// The seller as it stands on every paper from now on.
pub(super) async fn seller(db: &mut PgConnection) -> Result<Option<Seller>, Problem> {
    let v = sqlx::query!(
        "select registered_name, trade_name, tin, branch_code, registered_address from venue"
    )
    .fetch_optional(db)
    .await?;
    Ok(v.map(|v| Seller {
        registered_name: v.registered_name,
        trade_name: v.trade_name,
        tin: words::tin(&format!("{}{}", v.tin, v.branch_code)),
        address: v.registered_address,
    }))
}

async fn venue(db: &mut PgConnection) -> Result<Venue, Problem> {
    let v = sqlx::query!(
        "select certificate_number, certificate_date, permit_number, invoices_since from venue"
    )
    .fetch_one(&mut *db)
    .await?;
    let numbers = match (v.certificate_number, v.certificate_date, v.permit_number) {
        (Some(certificate), Some(date), Some(permit)) => {
            Some((certificate, date.to_jiff(), permit))
        }
        _ => None,
    };
    Ok(Venue {
        seller: seller(db)
            .await?
            .ok_or_else(|| Problem::broken("no venue"))?,
        invoices_since: v.invoices_since.map(|t| t.to_jiff()),
        numbers,
    })
}

/// The money of this sale: what was due, arrived and was not sent back, not an extra that stands on the To settle list.
async fn payments(db: &mut PgConnection, booking: Uuid) -> Result<Vec<Payment>, Problem> {
    let rows = sqlx::query!(
        r#"select method, reference_number, arrived_on,
             least(amount_due, coalesce(amount_arrived, amount_due) - refunded_total) as "kept!"
           from payment where booking_id = $1 and decision = 'approved'
             and coalesce(amount_arrived, amount_due) > refunded_total
           order by sent_at, id"#,
        booking
    )
    .fetch_all(db)
    .await?;
    let line = rows.into_iter().map(|p| Payment {
        method: method(&p.method).to_owned(),
        date: words::long_date(p.arrived_on.to_jiff()),
        reference: p.reference_number,
        amount: p.kept,
    });
    Ok(line.collect())
}

struct Hour {
    starts_at: Timestamp,
    court: String,
    price: Money,
    lost: bool,
}

async fn hours(db: &mut PgConnection, booking: Uuid) -> Result<Vec<Hour>, Problem> {
    let rows = sqlx::query!(
        r#"select l.starts_at, l.price, l.lost_at is not null as "lost!", c.name as court
           from booking_line l join court c on c.id = l.court_id where l.booking_id = $1 order by l.starts_at"#,
        booking
    )
    .fetch_all(db)
    .await?;
    let hour = rows.into_iter().map(|r| Hour {
        starts_at: r.starts_at.to_jiff(),
        court: r.court,
        price: r.price,
        lost: r.lost,
    });
    Ok(hour.collect())
}

/// "Court 2, Wed 3 March 2027, 7 to 9 PM". Hours in a row that cost the same share a line.
fn lines<'a>(hours: impl Iterator<Item = &'a Hour>) -> Vec<Line> {
    let hours: Vec<&Hour> = hours.collect();
    let together = |a: &&Hour, b: &&Hour| {
        a.court == b.court
            && a.price == b.price
            && b.starts_at.duration_since(a.starts_at) == SignedDuration::from_hours(1)
    };
    let line = |row: &[&Hour]| {
        let starts: Vec<_> = row.iter().map(|h| h.starts_at).collect();
        let day = rules::day_of(starts[0]).strftime("%a %-d %B %Y");
        Line {
            text: format!("{}, {day}, {}", row[0].court, words::hours(&starts)),
            hours: row.len() as u32,
            price: row[0].price,
            amount: row.iter().map(|h| h.price).sum(),
        }
    };
    hours.chunk_by(together).map(line).collect()
}

/// The first group of lines that adds up to this list price. Without one, a single line that says which part.
fn that_add_up(groups: Vec<Vec<Line>>, listed: Money, otherwise: &str) -> Vec<Line> {
    let fits = |lines: &Vec<Line>| {
        !lines.is_empty() && lines.iter().map(|l| l.amount).sum::<Money>() == listed
    };
    groups.into_iter().find(fits).unwrap_or_else(|| {
        vec![Line {
            text: otherwise.to_owned(),
            hours: 1,
            price: listed,
            amount: listed,
        }]
    })
}

/// The hours the booking still has, or all it had when a block took some while the payment was being checked.
async fn lines_sold(
    db: &mut PgConnection,
    booking: Uuid,
    listed: Money,
) -> Result<Vec<Line>, Problem> {
    let hours = hours(db, booking).await?;
    let kept = lines(hours.iter().filter(|h| !h.lost));
    let all = lines(hours.iter());
    let part = part_of(if kept.is_empty() { &all } else { &kept });
    Ok(that_add_up(vec![kept, all], listed, &part))
}

/// For a single line, when money went back that is no whole number of hours.
fn part_of(lines: &[Line]) -> String {
    let hours: Vec<_> = lines.iter().map(|l| l.text.as_str()).collect();
    format!("Part of the price of {}", hours.join("; "))
}

/// Everything on the invoice, or the hours a block took, or those that were left, and nothing a second time.
async fn lines_given_back(
    db: &mut PgConnection,
    booking: Uuid,
    invoice: &Invoice,
    listed: Money,
) -> Result<Vec<Line>, Problem> {
    let hours = hours(db, booking).await?;
    let sold = &invoice.paper.lines;
    let lost = lines(hours.iter().filter(|h| h.lost));
    let kept = lines(hours.iter().filter(|h| !h.lost));
    let groups = [sold.clone(), lost, kept].into_iter();
    let new = groups.filter(|lines| !invoice.given_back.contains(lines));
    Ok(that_add_up(new.collect(), listed, &part_of(sold)))
}

/// No request waits this long for the number series: its time limit is 30 seconds (people/access/outside.rs).
const LONGEST_WAIT: SignedDuration = SignedDuration::from_mins(1);

struct Next {
    number: i32,
    /// The moment of the paper: `now`, or a little later.
    at: Timestamp,
    /// "000001 to 100000"
    range: String,
}

/// No gap and no number twice: the row stays locked until the commit, and a failed step gives the number back.
async fn next_number(
    db: &mut PgConnection,
    now: Timestamp,
    kind: PaperKind,
) -> Result<Next, Problem> {
    let row = sqlx::query!(
        "update number_series set last_number = greatest(last_number + 1, range_from) where kind = $1
         returning last_number, range_from, range_to",
        word(kind)
    )
    .fetch_one(&mut *db)
    .await
    .map_err(|e| {
        if broke_rule(&e, "number_series_range") {
            let message = "All numbers of the BIR certificate are used. The owner has to type in the next range first.";
            return Problem::conflict("numbers_used_up", message);
        }
        e.into()
    })?;
    // A higher number has no earlier date. `now` may be from before the wait for that row, and then the paper this one
    // waited for is a little later.
    let last = sqlx::query_scalar!(
        "select issued_at from sales_document where kind = $1 order by number desc limit 1",
        word(kind)
    )
    .fetch_optional(db)
    .await?;
    // A paper from further ahead was dated by a clock that was wrong. Its date must not spread.
    let last = last.map(|at| at.to_jiff());
    let last = last.filter(|at| at.duration_since(now) <= LONGEST_WAIT);
    Ok(Next {
        number: row.last_number,
        at: last.map_or(now, |at| at.max(now)),
        range: format!(
            "{} to {}",
            six_digits(row.range_from),
            six_digits(row.range_to)
        ),
    })
}

/// The kind as the tables call it.
fn word(kind: PaperKind) -> &'static str {
    match kind {
        PaperKind::Invoice => "invoice",
        PaperKind::CreditMemo => "credit_memo",
        PaperKind::PaymentReceipt => "payment_receipt",
    }
}

struct Document {
    booking: Uuid,
    number: Option<i32>,
    corrects: Option<Uuid>,
    discount_kind: Option<String>,
    paper_invoice: Option<(String, Date)>,
    amounts: Amounts,
    paper: Paper,
}

/// The columns say the same as the page, for lists and sums. The table refuses amounts that do not add up.
async fn write(db: &mut PgConnection, now: Timestamp, d: Document) -> Result<Issued, Problem> {
    let id = Uuid::now_v7();
    let (paper, amounts) = (&d.paper, &d.amounts);
    // It can never be changed, so one that cannot be printed must not be saved, and its number goes back.
    papers::check(paper).map_err(|e| Problem::broken(&format!("paper: {e}")))?;
    let company = paper.buyer.company.as_ref();
    let (paper_number, paper_date) = d.paper_invoice.unzip();
    sqlx::query!(
        "insert into sales_document (id, kind, number, booking_id, payment_id, corrects, reason, issued_at, issued_on,
           paper_number, paper_date, buyer_name, buyer_address, buyer_tin, discount_kind, discount_id_number,
           listed, before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content)
         values ($1, $2, $3, $4, (select id from payment where booking_id = $4 and purpose = 'booking'), $5, $6, $7, $8,
           $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)",
        id,
        word(paper.kind),
        d.number,
        d.booking,
        d.corrects,
        paper.corrects.as_ref().map(|c| c.reason.as_str()),
        now.to_sqlx(),
        rules::day_of(now).to_sqlx(),
        paper_number,
        paper_date.map(|d| d.to_sqlx()),
        company.map_or(paper.buyer.name.as_str(), |c| c.name.as_str()),
        company.map(|c| c.address.as_str()),
        company.map(|c| c.tin.as_str()),
        d.discount_kind,
        paper.discount.as_ref().map(|d| d.id_number.as_str()),
        amounts.listed,
        amounts.before_vat,
        amounts.discount,
        amounts.vat,
        amounts.total,
        amounts.vatable_sales,
        amounts.vat_exempt_sales,
        Json(paper) as _,
    )
    .execute(db)
    .await?;
    Ok(Issued {
        id,
        number: d.number,
    })
}
