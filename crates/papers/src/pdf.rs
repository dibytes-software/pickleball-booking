use std::sync::LazyLock;

use jiff::tz::TimeZone;
use rules::words::pesos;
use serde_json::{Value, json};
use typst::foundations::{Datetime, Dict, IntoValue};
use typst::layout::{Frame, FrameItem};
use typst::text::TextItem;
use typst_as_lib::{TypstEngine, TypstTemplateMainFile};
use typst_pdf::{PdfOptions, Timestamp};

use crate::{Money, Paper, PaperError, PaperKind};

/// Montserrat and Newsreader, cut from the variable fonts at github.com/google/fonts. Both hold the ₱. The others are
/// only asked for letters that these two do not have, because people write their names in any alphabet: Droid has the
/// Chinese and Japanese ones, Nanum the Korean ones, and cut-noto.py makes the rest.
static FONTS: [&[u8]; 24] = [
    include_bytes!("../fonts/Montserrat-Regular.ttf"),
    include_bytes!("../fonts/Montserrat-SemiBold.ttf"),
    include_bytes!("../fonts/Newsreader-Medium.ttf"),
    include_bytes!("../fonts/DroidSansFallback-Full.ttf"),
    include_bytes!("../fonts/NanumGothic-Regular.ttf"),
    include_bytes!("../fonts/Noto-Arabic.ttf"),
    include_bytes!("../fonts/Noto-Armenian.ttf"),
    include_bytes!("../fonts/Noto-Bengali.ttf"),
    include_bytes!("../fonts/Noto-Emoji.ttf"),
    include_bytes!("../fonts/Noto-Ethiopic.ttf"),
    include_bytes!("../fonts/Noto-Georgian.ttf"),
    include_bytes!("../fonts/Noto-Gujarati.ttf"),
    include_bytes!("../fonts/Noto-Gurmukhi.ttf"),
    include_bytes!("../fonts/Noto-Hebrew.ttf"),
    include_bytes!("../fonts/Noto-Kannada.ttf"),
    include_bytes!("../fonts/Noto-Khmer.ttf"),
    include_bytes!("../fonts/Noto-Lao.ttf"),
    include_bytes!("../fonts/Noto-Malayalam.ttf"),
    include_bytes!("../fonts/Noto-Myanmar.ttf"),
    include_bytes!("../fonts/Noto-Sans.ttf"),
    include_bytes!("../fonts/Noto-Sinhala.ttf"),
    include_bytes!("../fonts/Noto-Tamil.ttf"),
    include_bytes!("../fonts/Noto-Telugu.ttf"),
    include_bytes!("../fonts/Noto-Thai.ttf"),
];

static ENGINE: LazyLock<TypstEngine<TypstTemplateMainFile>> = LazyLock::new(|| {
    TypstEngine::builder()
        .main_file(include_str!("paper.typ"))
        .fonts(FONTS)
        .build()
});

/// Lays the paper out on A4 and returns the PDF file. The same input gives the same bytes.
pub fn pdf(paper: &Paper) -> Result<Vec<u8>, PaperError> {
    drawn(paper).map(|(file, _)| file)
}

/// The file of `pdf`, and whether a letter on it has no shape in any of our fonts.
pub fn drawn(paper: &Paper) -> Result<(Vec<u8>, bool), PaperError> {
    check(paper)?;
    // The data goes in as one JSON value, so nothing in it can be read as markup.
    let inputs = Dict::from_iter([("paper".into(), view(paper).to_string().into_value())]);
    let page = ENGINE
        .compile_with_input(inputs)
        .output
        .map_err(|e| PaperError::Layout(e.to_string()))?;
    let options = PdfOptions {
        timestamp: made_at(paper),
        ..Default::default()
    };
    let gap = page
        .pages()
        .iter()
        .any(|page| runs(&page.frame).into_iter().any(has_gap));
    let file = typst_pdf::pdf(&page, &options);
    let file = file.map_err(|e| PaperError::Layout(format!("{e:?}")))?;
    Ok((file, gap))
}

/// All texts on a page.
fn runs(frame: &Frame) -> Vec<&TextItem> {
    let items = frame.items().flat_map(|(_, item)| match item {
        FrameItem::Group(group) => runs(&group.frame),
        FrameItem::Text(text) => vec![text],
        _ => Vec::new(),
    });
    items.collect()
}

/// Shape 0 of each font is the one for letters that it does not have.
fn has_gap(run: &TextItem) -> bool {
    run.glyphs.iter().any(|glyph| glyph.id == 0)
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

fn made_at(paper: &Paper) -> Option<Timestamp> {
    let t = TimeZone::UTC.to_datetime(paper.made_at);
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
                "price": pesos(line.price),
                "amount": pesos(line.amount),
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
        "total": pesos(paper.total),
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
        ("Price before VAT", pesos(paper.before_vat)),
        (discount, pesos(less)),
        ("Sales with VAT", pesos(with_vat)),
        ("Sales free of VAT", pesos(free)),
        ("Zero-rated sales", pesos(Money::ZERO)),
        ("VAT, 12%", pesos(paper.vat)),
    ]
}

/// What stands below the total: why it is lower, and how it was paid.
fn details(paper: &Paper) -> Vec<Value> {
    let mut details = Vec::new();
    if let Some(d) = &paper.discount {
        let mut rows = vec![
            format!("{}, ID number {}", d.card, d.id_number),
            format!("20% off the price before VAT: {}", pesos(d.amount)),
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
                let paid = format!("{} by {}, {}", pesos(p.amount), p.method, p.date);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The fonts of a page with this name on it, and the texts in which a letter has no shape.
    fn fonts_and_gaps(name: &str) -> (Vec<String>, Vec<String>) {
        let paper = json!({
            "title": "Invoice", "kind": "Invoice", "number": null, "date": "", "warning": null, "reprint": false,
            "sample": false, "lines": [], "amounts": [["VAT", "₱1"], ["Price", "₱2"]], "total": "₱3", "details": [],
            "seller": {"registered_name": "", "trade_name": name, "tin": "", "address": ""},
            "notes": [{"title": name, "rows": [name]}], "approvals": null,
        });
        let inputs = Dict::from_iter([("paper".into(), paper.to_string().into_value())]);
        let page = ENGINE.compile_with_input(inputs).output.expect("a page");
        typst_pdf::pdf(&page, &PdfOptions::default()).expect("a file");
        let runs = runs(&page.pages()[0].frame);
        let font = |run: &&TextItem| run.font.font().info().family.to_string();
        let mut fonts: Vec<_> = runs.iter().map(font).collect();
        fonts.sort();
        fonts.dedup();
        let gaps = runs
            .iter()
            .filter(|run| has_gap(run))
            .map(|run| run.text.to_string());
        (fonts, gaps.collect())
    }

    #[test]
    fn a_name_in_any_alphabet_has_all_its_letters() {
        for name in [
            "王秀英 陳大文 歐陽娜娜",
            "山田太郎 さくら カタカナ 髙橋",
            "김민준 이서연 뷁",
            "Ana 🎾🏓 😀 ❤️ 👍🏽 👨‍👩‍👧 🇵🇭",
            "Γιώργος Дмитрий Nguyễn Thị Hằng",
            "محمد أحمد",
            "דוד לוי",
            "สมชาย ใจดี",
            "प्रिया शर्मा",
            "রহিম தமிழ் తెలుగు ગુજરાતી ਗੁਰਪ੍ਰੀਤ ಕನ್ನಡ മലയാളം",
            "සිංහල ខ្មែរ ລາວ မြန်မာ ქართული Հայերեն አማርኛ",
        ] {
            let gaps = fonts_and_gaps(name).1;
            assert!(gaps.is_empty(), "{name}: no shape in {gaps:?}");
        }
        // So this test would see one.
        assert!(!fonts_and_gaps("\u{13000}").1.is_empty(), "a hieroglyph");
    }

    #[test]
    fn latin_letters_keep_the_two_fonts_of_the_design() {
        let (fonts, gaps) = fonts_and_gaps("Ana Peña & Søn, ₱400.00 – “Łódź”");
        assert_eq!(fonts, ["Montserrat", "Newsreader"]);
        assert!(gaps.is_empty(), "{gaps:?}");
    }
}
