#![allow(clippy::unwrap_used)]

// Only the printed side of FR-34, FR-36, FR-37, FR-39 and FR-42. No test here carries the name of a row: the proof
// list would count it as done, and issuing, sending and guarding a paper is the work of the server.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings, render};
use image::{Rgb, RgbaImage};
use papers::{
    Approvals, Buyer, Company, Corrects, Discount, Line, List, Money, Paper, PaperError,
    PaperInvoice, PaperKind, Payment, Seller, list_pdf, pdf, qr_png,
};

fn money(text: &str) -> Money {
    text.parse().unwrap()
}

/// Ana's hour of GV-55: Court 2, Wednesday 7 to 8 PM, paid by GCash.
fn invoice() -> Paper {
    Paper {
        kind: PaperKind::Invoice,
        number: Some("000042".into()),
        date: "2 March 2027".into(),
        made_at: "2027-03-02T09:12:00Z".parse().unwrap(),
        seller: Seller {
            registered_name: "Baseline Sports Inc.".into(),
            trade_name: "Baseline Pickleball".into(),
            tin: "123-456-789-00000".into(),
            address: "12 Mabini Street, Quezon City, 1100 Metro Manila".into(),
        },
        buyer: Buyer {
            name: "Ana Reyes".into(),
            company: None,
        },
        lines: vec![line("Court 2, Wed 3 March 2027, 7 to 8 PM", 1, "400")],
        before_vat: money("357.14"),
        discount: None,
        vat: money("42.86"),
        total: money("400.00"),
        payments: vec![Payment {
            method: "GCash".into(),
            date: "2 March 2027".into(),
            reference: Some("1234567890123".into()),
            amount: money("400.00"),
        }],
        approvals: Some(Approvals {
            certificate: "AC-039-012027-000123".into(),
            certificate_date: "15 January 2027".into(),
            number_range: "000001 to 100000".into(),
            permit: "PTI-039-2027-0456".into(),
        }),
        paper_invoice: None,
        corrects: None,
        sample: false,
        reprint: false,
    }
}

fn line(text: &str, hours: u32, price: &str) -> Line {
    Line {
        text: text.into(),
        hours,
        price: money(price),
        amount: money(price) * Money::from(hours),
    }
}

fn senior() -> Paper {
    Paper {
        buyer: Buyer {
            name: "Ramon Cruz".into(),
            company: None,
        },
        discount: Some(Discount {
            card: "Senior citizen card".into(),
            id_number: "QC-2019-55501".into(),
            amount: money("71.43"),
            vat_exempt: true,
        }),
        vat: money("0"),
        total: money("285.71"),
        ..invoice()
    }
}

fn athlete() -> Paper {
    Paper {
        discount: Some(Discount {
            card: "National athlete card".into(),
            id_number: "PSC-0099".into(),
            amount: money("71.43"),
            vat_exempt: false,
        }),
        vat: money("34.29"),
        total: money("320.00"),
        ..invoice()
    }
}

fn credit_memo() -> Paper {
    Paper {
        kind: PaperKind::CreditMemo,
        number: Some("000001".into()),
        date: "4 March 2027".into(),
        corrects: Some(Corrects {
            number: "000042".into(),
            date: "2 March 2027".into(),
            reason: "Rain closed the court".into(),
        }),
        payments: vec![],
        ..invoice()
    }
}

fn payment_receipt() -> Paper {
    Paper {
        kind: PaperKind::PaymentReceipt,
        number: None,
        approvals: None,
        ..invoice()
    }
}

/// All text of the PDF with single spaces.
fn text(paper: &Paper) -> String {
    let file = pdf(paper).unwrap();
    let text = pdf_extract::extract_text_from_mem(&file).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn assert_shows(paper: &Paper, items: &[&str]) {
    let text = text(paper);
    for item in items {
        assert!(text.contains(item), "{item:?} is missing in: {text}");
    }
}

const SELLER_AND_COURT: [&str; 11] = [
    "Baseline Sports Inc.",
    "Baseline Pickleball",
    "VAT Reg TIN 123-456-789-00000",
    "12 Mabini Street, Quezon City, 1100 Metro Manila",
    "Court, date and hours",
    "Hours",
    "Price per hour",
    "Amount",
    "Court 2, Wed 3 March 2027, 7 to 8 PM",
    "₱400.00",
    "Zero-rated sales ₱0.00",
];

const APPROVALS: &str = "Certificate number AC-039-012027-000123 of 15 January 2027, \
    numbers 000001 to 100000. Permit number PTI-039-2027-0456.";

#[test]
fn an_invoice_shows_every_listed_item() {
    let paper = invoice();
    assert_shows(&paper, &SELLER_AND_COURT);
    assert_shows(
        &paper,
        &[
            "Invoice",
            "No. 000042",
            "2 March 2027",
            "Buyer Ana Reyes",
            "Price before VAT ₱357.14",
            "Discount ₱0.00",
            "Sales with VAT ₱357.14",
            "Sales free of VAT ₱0.00",
            "VAT, 12% ₱42.86",
            "Total ₱400.00",
            "₱400.00 by GCash, 2 March 2027, reference number 1234567890123",
            APPROVALS,
        ],
    );
    let text = text(&paper);
    for absent in ["REPRINT", "SAMPLE", "NOT VALID", "Credit memo", "Corrects"] {
        assert!(!text.contains(absent), "{absent} in: {text}");
    }
}

#[test]
fn a_senior_pays_no_vat() {
    assert_shows(
        &senior(),
        &[
            "Price before VAT ₱357.14",
            "Less 20% discount ₱71.43",
            "Sales with VAT ₱0.00",
            "Sales free of VAT ₱285.71",
            "VAT, 12% ₱0.00",
            "Total ₱285.71",
            "Senior citizen card, ID number QC-2019-55501",
            "20% off the price before VAT: ₱71.43",
            "VAT-exempt",
        ],
    );
}

#[test]
fn an_athlete_pays_vat_on_what_is_left() {
    let paper = athlete();
    assert_shows(
        &paper,
        &[
            "Less 20% discount ₱71.43",
            "Sales with VAT ₱285.71",
            "Sales free of VAT ₱0.00",
            "VAT, 12% ₱34.29",
            "Total ₱320.00",
            "National athlete card, ID number PSC-0099",
        ],
    );
    assert!(!text(&paper).contains("VAT-exempt"));
}

fn company() -> Paper {
    Paper {
        buyer: Buyer {
            name: "Carla Santos".into(),
            company: Some(Company {
                name: "Peña & Søn Trading Corp.".into(),
                address: "Unit 5, 88 Rizal Avenue, Makati".into(),
                tin: "987-654-321-00001".into(),
            }),
        },
        lines: vec![
            line("Court 1, Wed 3 March 2027, 3 to 4 PM", 1, "300"),
            line("Court 1, Wed 3 March 2027, 4 to 7 PM", 3, "400"),
        ],
        before_vat: money("1339.29"),
        vat: money("160.71"),
        total: money("1500"),
        ..invoice()
    }
}

#[test]
fn a_company_stands_with_address_and_tin() {
    assert_shows(
        &company(),
        &[
            "Carla Santos",
            "Peña & Søn Trading Corp.",
            "Unit 5, 88 Rizal Avenue, Makati",
            "TIN 987-654-321-00001",
            "3 ₱400.00 ₱1,200.00",
            "Total ₱1,500.00",
        ],
    );
}

#[test]
fn a_credit_memo_cites_the_invoice_and_the_reason() {
    let paper = credit_memo();
    assert_shows(&paper, &SELLER_AND_COURT);
    assert_shows(
        &paper,
        &[
            "Credit memo",
            "No. 000001",
            "4 March 2027",
            "Invoice 000042 of 2 March 2027",
            "Reason: Rain closed the court",
            "VAT, 12% ₱42.86",
            "Total ₱400.00",
            APPROVALS,
        ],
    );
}

#[test]
fn a_payment_receipt_warns_and_has_no_number() {
    let paper = payment_receipt();
    assert_shows(&paper, &SELLER_AND_COURT);
    assert_shows(
        &paper,
        &[
            "Payment receipt",
            "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX",
            "Total ₱400.00",
        ],
    );
    let text = text(&paper);
    for absent in ["No. ", "Invoice", "Certificate", "Permit"] {
        assert!(!text.contains(absent), "{absent} in: {text}");
    }
    let numbered = Paper {
        number: Some("000042".into()),
        ..paper
    };
    assert!(matches!(pdf(&numbered), Err(PaperError::NumberOnReceipt)));
}

fn reprint() -> Paper {
    Paper {
        reprint: true,
        ..invoice()
    }
}

#[test]
fn a_copy_says_reprint() {
    assert_shows(&reprint(), &["REPRINT", "No. 000042"]);
}

fn sample() -> Paper {
    Paper {
        sample: true,
        number: Some("000777".into()),
        paper_invoice: Some(PaperInvoice {
            number: "000555".into(),
            date: "3 March 2027".into(),
        }),
        ..credit_memo()
    }
}

#[test]
fn a_sample_says_so_and_never_shows_a_real_number() {
    let paper = sample();
    assert_shows(&paper, &["No. SAMPLE", "Invoice SAMPLE of 2 March 2027"]);
    let text = text(&paper);
    for real in ["000777", "000042", "000555", "AC-039", "PTI-039"] {
        assert!(!text.contains(real), "{real} in: {text}");
    }
    // Before the certificate and the permit there is nothing else to give.
    let early = Paper {
        number: None,
        approvals: None,
        ..paper
    };
    assert!(pdf(&early).is_ok());
}

fn outage() -> Paper {
    Paper {
        number: Some("000043".into()),
        date: "4 March 2027".into(),
        paper_invoice: Some(PaperInvoice {
            number: "000124".into(),
            date: "3 March 2027".into(),
        }),
        ..invoice()
    }
}

#[test]
fn an_invoice_cites_the_paper_number() {
    assert_shows(
        &outage(),
        &["No. 000043", "Paper invoice 000124 of 3 March 2027"],
    );
}

#[test]
fn text_of_players_is_never_read_as_markup() {
    let names = [
        r##"#eval("1") *bold* _it_ $x$"##,
        "<script>alert(1)</script>",
        "'; drop table \"booking\"; -- // no",
        r"= Title \ #sys.inputs @ref `code` [x](y)",
    ];
    for name in names {
        let mut paper = company();
        paper.buyer.name = name.into();
        paper.lines[0].text = name.into();
        let company = paper.buyer.company.as_mut().unwrap();
        company.address = name.into();
        let text = text(&paper);
        assert_eq!(text.matches(name).count(), 3, "{name} in: {text}");
    }
    // The longest name without a space stays on the page and complete.
    let mut paper = invoice();
    paper.buyer.name = "W".repeat(80);
    let text = text(&paper).replace([' ', '\u{200b}'], "");
    assert!(text.contains(&paper.buyer.name), "{text}");
}

#[test]
fn papers_that_would_be_wrong_are_refused() {
    let wrong = |change: fn(&mut Paper)| {
        let mut paper = credit_memo();
        change(&mut paper);
        pdf(&paper).unwrap_err().to_string()
    };
    assert_eq!(wrong(|p| p.number = None), "this paper needs a number");
    assert_eq!(
        wrong(|p| p.approvals = None),
        "this paper needs certificate and permit numbers"
    );
    assert_eq!(
        wrong(|p| p.corrects = None),
        "this paper needs the invoice it corrects"
    );
    assert_eq!(
        wrong(|p| p.lines.clear()),
        "this paper needs at least one line"
    );
    let amounts = "the amounts do not add up to the total";
    assert_eq!(wrong(|p| p.total = money("400.01")), amounts);
    assert_eq!(wrong(|p| p.vat = money("42.855")), amounts);
}

/// Puts a page as PNG into target/papers, and says how large it is.
fn save_picture(page: &Page<'_>, scale: f32, name: &str) -> (u32, u32) {
    let settings = RenderSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
        ..Default::default()
    };
    let picture = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &settings,
    );
    let (width, height) = (u32::from(picture.width()), u32::from(picture.height()));
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/papers");
    RgbaImage::from_raw(width, height, picture.data_as_u8_slice().to_vec())
        .unwrap()
        .save(format!("{folder}/{name}.png"))
        .unwrap();
    (width, height)
}

/// Also puts each paper as PDF and PNG into target/papers, for people to look at.
#[test]
fn every_paper_is_one_small_page_and_always_the_same_bytes() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/papers");
    std::fs::create_dir_all(folder).unwrap();
    let mut full = Paper {
        reprint: true,
        paper_invoice: outage().paper_invoice,
        buyer: company().buyer,
        payments: [senior().payments, senior().payments].concat(),
        ..senior()
    };
    full.lines = (1..=4)
        .map(|hour| {
            line(
                &format!("Court 2, Wed 3 March 2027, {hour} to {} PM", hour + 1),
                1,
                "400",
            )
        })
        .collect();
    let papers = [
        ("invoice", invoice()),
        ("senior", senior()),
        ("athlete", athlete()),
        ("company", company()),
        ("credit-memo", credit_memo()),
        ("payment-receipt", payment_receipt()),
        ("reprint", reprint()),
        ("sample", sample()),
        ("outage", outage()),
        ("full", full),
    ];
    for (name, paper) in papers {
        let file = pdf(&paper).unwrap();
        assert!(file == pdf(&paper).unwrap(), "{name} differs");
        println!("{name}: {} bytes", file.len());
        assert!(file.len() < 150_000, "{name}: {} bytes", file.len());
        std::fs::write(format!("{folder}/{name}.pdf"), &file).unwrap();

        let document = Pdf::new(file).unwrap();
        assert_eq!(document.pages().len(), 1, "{name}");
        let size = save_picture(&document.pages()[0], 1.5, name);
        assert_eq!(size, (892, 1262), "{name} is not A4");
    }
}

/// The busiest month there can be: five courts, fifteen hours, thirty days. Also puts the first and the last page into
/// target/papers.
#[test]
fn a_list_has_its_heading_on_every_page_and_lies_on_its_side() {
    let row = |n: usize| -> Vec<String> {
        let long = n % 7 == 0;
        let (name, tin, address) = if long {
            (
                "Montserrat-Villanueva Trading and Sports Corp.",
                "123-456-789-00000",
                "88 Kabihasnan-Sucat Road, Barangay San Dionisio, Parañaque City",
            )
        } else {
            ("Ana Reyes", "", "")
        };
        let paper = if long { "ABCDEFGH-12345678901" } else { "" };
        let number = format!("{n:06}");
        let line = "Court 2, Wed 3 March 2027, 7 to 8 PM";
        [
            [
                "2027-03-02",
                "Paper invoice",
                number.as_str(),
                "000041",
                paper,
                "2027-03-01",
            ],
            [name, tin, address, line, "-10000.00", "0.00"],
            [
                "-10000.00",
                "-10000.00",
                "0.00",
                "-1200.00",
                "-11200.00",
                "KT7-42Q",
            ],
        ]
        .concat()
        .iter()
        .map(ToString::to_string)
        .collect()
    };
    let columns = [
        ("Date", 29),
        ("Document", 26),
        ("Number", 24),
        ("Corrects invoice", 24),
        ("Paper invoice number", 26),
        ("Paper invoice date", 29),
        ("Customer", 40),
        ("TIN", 35),
        ("Address", 40),
        ("Description", 52),
        ("Price before VAT", 32),
        ("Discount", 26),
        ("Net sales", 32),
        ("Sales with VAT", 32),
        ("Sales free of VAT", 26),
        ("VAT", 28),
        ("Total", 32),
        ("Booking code", 26),
    ];
    let totals = [vec![""; 10], vec!["10950000.00"; 7], vec![""]].concat();
    let list = List {
        seller: invoice().seller,
        title: "Sales list, 1 March 2027 to 31 March 2027".into(),
        made_at: invoice().made_at,
        columns: columns.map(|(name, width)| (name.into(), width)).to_vec(),
        rows: (1..=2250).map(row).collect(),
        totals: totals.iter().map(ToString::to_string).collect(),
    };
    let began = std::time::Instant::now();
    let file = list_pdf(&list).unwrap();
    println!("list: {} bytes, {:?}", file.len(), began.elapsed());
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/papers");
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(format!("{folder}/list.pdf"), &file).unwrap();

    let texts = pdf_extract::extract_text_from_mem_by_pages(&file).unwrap();
    let document = Pdf::new(file).unwrap();
    let pages = document.pages();
    assert!(pages.len() > 50 && texts.len() == pages.len());
    for (page, (paper, text)) in (1..).zip(pages.iter().zip(&texts)) {
        let (width, height) = paper.render_dimensions();
        assert_eq!(
            (width.round(), height.round()),
            (842.0, 595.0),
            "page {page}"
        );
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for part in [
            "Baseline Pickleball, Baseline Sports Inc.",
            "VAT Reg TIN 123-456-789-00000",
            "Sales list, 1 March 2027 to 31 March 2027",
            format!("Page {page} of {}", pages.len()).as_str(),
            "Price before VAT",
        ] {
            assert!(
                text.contains(part),
                "{part:?} is missing on page {page}: {text}"
            );
        }
    }
    for (name, page) in [("list-first", 0), ("list-last", pages.len() - 1)] {
        save_picture(&pages[page], 2.0, name);
    }
}

#[test]
fn a_qr_code_can_be_read_and_has_its_colours_and_edge() {
    let link = "https://booking.example/staff/check-in?code=7F3K-Q2MD-9XTA-41ZB";
    let picture = image::load_from_memory(&qr_png(link)).unwrap().into_rgb8();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/papers");
    std::fs::create_dir_all(folder).unwrap();
    picture.save(format!("{folder}/qr.png")).unwrap();

    let (green, cream) = (Rgb([0x1f, 0x36, 0x33]), Rgb([0xf9, 0xed, 0xd3]));
    assert!(picture.pixels().all(|p| *p == green || *p == cream));
    assert!(picture.width() >= 720 && picture.width() == picture.height());
    let edge = (0..picture.width()).find(|i| *picture.get_pixel(*i, *i) == green);
    let module = (edge.unwrap()..).find(|i| *picture.get_pixel(*i, *i) == cream);
    let module = module.unwrap() - edge.unwrap();
    assert_eq!(edge.unwrap(), 4 * module);

    let grey = image::imageops::grayscale(&picture);
    let side = grey.width() as usize;
    let mut seen = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
        grey.get_pixel(x as u32, y as u32)[0]
    });
    assert_eq!(seen.detect_grids()[0].decode().unwrap().1, link);
}
