//! What the golden examples leave open: every total, every field, the forms in JSON.

use jiff::civil::{Date, date};
use jiff::{Timestamp, ToSpan};
use rules::*;

fn at(local: &str) -> Timestamp {
    format!("{local}+08:00").parse().expect("a moment")
}

/// From May to July 1990 the clocks in Manila were an hour ahead. A law may bring that back.
#[test]
fn in_a_summer_time_the_hours_are_those_on_the_clock() {
    let moment = |utc: &str| utc.parse::<Timestamp>().expect("a moment");
    let june = date(1990, 6, 30);
    assert_eq!(at_hour(june, 19), moment("1990-06-30T10:00:00Z"));
    assert_eq!(at_hour(june, 24), moment("1990-06-30T15:00:00Z"));
    assert_eq!(day_of(moment("1990-06-30T15:00:00Z")), date(1990, 7, 1));
    // It ended at midnight, so that day had 25 hours.
    let last = date(1990, 7, 28);
    assert_eq!((at_hour(last, 24) - at_hour(last, 0)).as_hours(), 25);
}

/// Half up, in whole centavos: an independent way to the same amounts.
fn rounded(numerator: i64, denominator: i64) -> i64 {
    (2 * numerator + denominator) / (2 * denominator)
}

#[test]
fn amounts_add_up_for_every_total_and_kind() {
    let small = 0..=50_000;
    let large = (50_000..=40_000_000).step_by(1_999);
    let kinds = DiscountKind::ALL.iter().copied().map(Some).chain([None]);
    let centavos = |amount: i64| Money::new(amount, 2);
    for kind in kinds {
        for listed in small.clone().chain(large.clone()) {
            let got = amounts(centavos(listed), kind);
            assert_eq!(got.before_vat - got.discount + got.vat, got.total);
            assert_eq!(
                got.vatable_sales + got.vat_exempt_sales + got.vat,
                got.total
            );

            let before_vat = rounded(listed * 100, 112);
            let discount = kind.map_or(0, |_| rounded(before_vat, 5));
            let left = before_vat - discount;
            let vat = match kind {
                None => listed - before_vat,
                Some(kind) if kind.vat_free() => 0,
                Some(_) => rounded(left * 12, 100),
            };
            let expected = [before_vat, discount, vat, left + vat].map(centavos);
            assert_eq!(
                [got.before_vat, got.discount, got.vat, got.total],
                expected,
                "{listed} centavos, {kind:?}"
            );
        }
    }
}

#[test]
fn amounts_are_text_with_two_places_in_json() {
    let json = serde_json::to_value(amounts(Money::from(400), Some(DiscountKind::Senior)));
    let expected = serde_json::json!({
        "listed": "400.00",
        "before_vat": "357.14",
        "discount": "71.43",
        "vat": "0.00",
        "total": "285.71",
        "vatable_sales": "0.00",
        "vat_exempt_sales": "285.71",
    });
    assert_eq!(json.expect("json"), expected);
}

#[test]
fn a_word_is_the_same_in_json_and_in_the_database() {
    for kind in DiscountKind::ALL {
        assert_eq!(kind.to_string().parse(), Ok(*kind));
        assert_eq!(serde_json::json!(kind), kind.as_str());
    }
    for method in PaymentMethod::ALL {
        assert_eq!(method.as_str().parse(), Ok(*method));
        assert_eq!(serde_json::json!(method), method.as_str());
    }
    for channel in Channel::ALL {
        assert_eq!(channel.as_str().parse(), Ok(*channel));
        assert_eq!(serde_json::json!(channel), channel.as_str());
    }
    assert_eq!("Senior".parse::<DiscountKind>(), Err(UnknownWord));
}

#[test]
fn door_asks_for_the_card_until_someone_has_seen_it() {
    let hours = [at_hour(date(2027, 3, 3), 19)];
    let ramon = AtTheDoor {
        court: "Court 3",
        name: "Ramon",
        hours: &hours,
        approved: true,
        code_replaced: false,
        checked_in: None,
        card_to_see: Some(DiscountKind::Senior),
    };
    let scan = |booking: &AtTheDoor| {
        let answer = at_the_door(at("2027-03-03T18:52:00"), Some(booking));
        (answer.as_str(), answer.sentence())
    };
    let sentence = "Look at the card first: Senior citizen".to_owned();
    assert_eq!(scan(&ramon), ("card", sentence));
    let seen = AtTheDoor {
        card_to_see: None,
        ..ramon
    };
    let sentence = "Court 3, 7 to 8 PM, Ramon, paid".to_owned();
    assert_eq!(scan(&seen), ("in", sentence));

    // A block took all of the hours: paid, but without a court.
    let no_court = AtTheDoor { hours: &[], ..seen };
    assert_eq!(scan(&no_court).0, "not_approved");
}

#[test]
fn selection_needs_whole_hours_of_one_open_day() {
    let sunday_closed = [Some((6, 24)), None, None, None, None, None, None];
    let opening = Opening::new(sunday_closed).expect("opening hours");
    let monday = date(2027, 3, 1);
    let check = |hours: &[Timestamp]| {
        check_selection(at("2027-03-01T10:00:00"), &opening, hours, Channel::Online)
    };
    assert_eq!(check(&[]), Err(SelectionProblem::NoHours));
    assert_eq!(
        check(&[at("2027-03-01T19:30:00")]),
        Err(SelectionProblem::NotOnTheHour)
    );
    assert_eq!(check(&[at_hour(monday, 23)]), Ok(()));
    assert_eq!(
        check(&[at_hour(monday, 23), at_hour(monday, 24)]),
        Err(SelectionProblem::NotOneDay)
    );
    assert_eq!(
        check(&[at_hour(date(2027, 3, 2), 19)]),
        Err(SelectionProblem::Closed)
    );
    // Moments at the end of the calendar are refused, they do not stop the app.
    assert!(check(&[Timestamp::MAX]).is_err());
    assert!(check(&[at_hour(Date::MAX, 24)]).is_err());
    assert!(check(&[at_hour(Date::MIN, 0)]).is_err());
}

#[test]
fn opening_hours_close_after_they_open() {
    assert!(Opening::new([Some((23, 6)); 7]).is_none());
    assert!(Opening::new([Some((6, 6)); 7]).is_none());
    assert!(Opening::new([Some((6, 25)); 7]).is_none());
    assert!(Opening::new([None; 7]).is_some());
}

#[test]
fn alert_waits_for_the_next_open_day() {
    let only_monday = [Some((8, 9)), None, None, None, None, None, None];
    let opening = Opening::new(only_monday).expect("opening hours");
    assert_eq!(
        alert_due_at(at("2027-03-01T08:50:00"), &opening),
        Some(at("2027-03-08T08:20:00"))
    );
    assert_eq!(
        alert_due_at(at("2027-03-01T08:50:00"), &Opening::default()),
        None
    );
}

#[test]
fn closed_hours_do_not_count_as_waiting() {
    let opening = Opening::new([Some((6, 23)); 7]).expect("opening hours");
    let in_time =
        |decided_at| is_checked_in_time(at("2027-03-03T22:55:00"), at(decided_at), &opening);
    assert!(in_time("2027-03-04T06:05:00"));
    assert!(!in_time("2027-03-04T06:05:01"));
}

/// FR-58: given opening at 6 AM, when it is 5 AM, then the email leaves.
#[test]
fn morning_list_leaves_one_hour_before_opening() {
    let opening = Opening::new([Some((6, 23)); 7]).expect("opening hours");
    assert_eq!(
        opening.morning_list_at(date(2027, 3, 3)),
        Some(at("2027-03-03T05:00:00"))
    );
    assert_eq!(Opening::default().morning_list_at(date(2027, 3, 3)), None);
}

#[test]
fn nothing_counted_is_neither_reached_nor_missed() {
    let numbers = success_numbers(&Counted::default());
    let reached = numbers.map(|number| number.reached);
    assert_eq!(reached, [Some(true), None, Some(true), None]);
}

#[test]
fn a_day_without_money_still_lists_every_method() {
    let day = serde_json::json!(closing_totals(&[]));
    let bank = serde_json::json!({ "method": "bank", "came_in": "0.00", "went_out": "0.00" });
    assert_eq!(day["methods"][3], bank);
    assert_eq!(day["came_in"], "0.00");
    assert_eq!(day["net"], "0.00");
}

#[test]
fn the_player_reads_why_a_payment_was_rejected() {
    let note = Some("The picture shows another payment");
    for reason in RejectReason::ALL {
        assert_eq!(reason.as_str().parse(), Ok(*reason));
        assert_eq!(serde_json::json!(reason), reason.as_str());
        let says_note = reason.sentence(note) == "The picture shows another payment";
        assert_eq!(says_note, *reason == RejectReason::Other);
    }
}

#[test]
fn clean_up_agrees_with_the_last_day_on_every_day() {
    let all = [
        Kept::TaxRecord,
        Kept::RejectedName,
        Kept::PrivateDetails,
        Kept::UnpaidHold,
        Kept::StaffAccount,
        Kept::ErrorLog,
    ];
    for what in all {
        // Four years hold every end of month, one of them with 29 February.
        for today in date(2036, 12, 1).series(1.day()).take(4 * 366) {
            let since = kept_since(what, today);
            let day_before = since - 1.day();
            assert!(keep_until(what, since) >= today, "{what:?} {today}");
            assert!(keep_until(what, day_before) < today, "{what:?} {today}");
        }
    }
}

#[test]
fn words_read_the_same_everywhere() {
    let day = date(2027, 3, 6);
    let hours = |starts: &[u8]| {
        let starts: Vec<_> = starts.iter().map(|hour| at_hour(day, *hour)).collect();
        words::day_hours(&starts)
    };
    assert_eq!(hours(&[19]), "Sat 6 Mar, 7 to 8 PM");
    assert_eq!(hours(&[11, 12]), "Sat 6 Mar, 11 AM to 1 PM");
    assert_eq!(hours(&[11]), "Sat 6 Mar, 11 AM to 12 PM");
    assert_eq!(hours(&[12]), "Sat 6 Mar, 12 to 1 PM");
    assert_eq!(hours(&[22, 23]), "Sat 6 Mar, 10 PM to midnight");
    assert_eq!(hours(&[17, 20]), "Sat 6 Mar, 5 to 6 PM and 8 to 9 PM");
    assert_eq!(words::time(at("2027-03-06T17:12:59")), "5:12 PM");
    assert_eq!(words::time(at("2027-03-06T00:05:00")), "12:05 AM");
    assert_eq!(words::long_date(day), "6 March 2027");
    assert_eq!(words::day_with_year(day), "Sat 6 Mar 2027");
    assert_eq!(words::tin("12345678900000"), "123-456-789-00000");
    let pesos = |centavos| words::pesos(Money::new(centavos, 2));
    assert_eq!(pesos(40_000), "₱400.00");
    assert_eq!(pesos(100_000_000), "₱1,000,000.00");
    assert_eq!(pesos(-120_050), "-₱1,200.50");
    assert_eq!(pesos(1), "₱0.01");
}

#[test]
fn booking_codes_are_easy_to_read_and_to_type() {
    for random in (0..u64::MAX).step_by((u64::MAX / 5_000) as usize) {
        let code = booking_code(random);
        assert_eq!(code.len(), 7);
        assert!(!code.contains(['0', 'O', '1', 'I', 'L']), "{code}");
        assert_eq!(parse_booking_code(&code), Some(code));
    }
    for typed in ["KT7-42Q", "kt742q", " kt7 42q ", "KT7–42Q"] {
        assert_eq!(parse_booking_code(typed).as_deref(), Some("KT7-42Q"));
    }
    for typed in ["", "KT7-42", "KT7-42QQ", "KT0-42Q", "Ana Cruz", "ñññ"] {
        assert_eq!(parse_booking_code(typed), None);
    }
}

#[test]
fn names_and_notes() {
    assert_eq!(input::name("  Ana \n Cruz "), Ok("Ana Cruz".to_owned()));
    assert_eq!(input::name("Ñó"), Ok("Ñó".to_owned()));
    assert!(input::name("A").is_err());
    assert!(input::name(&"a".repeat(80)).is_ok());
    assert!(input::name(&"a".repeat(81)).is_err());
    assert!(input::name("Ana\0Cruz").is_err());
    assert!(input::reason("Rain").is_err());
    assert_eq!(input::block_reason("rain"), Ok("rain".to_owned()));
    assert!(input::reason(&"a".repeat(300)).is_ok());
    assert!(input::reason(&"a".repeat(301)).is_err());
    assert!(input::password("eleven char").is_err());
    assert!(input::password("twelve chars").is_ok());
}

/// FR-4: "ana@" is refused and the field says what to fix.
#[test]
fn email_addresses() {
    for typed in [
        "ana@",
        "ana",
        "@example.com",
        "ana@example",
        "ana@example..com",
        "ana@-example.com",
        "ana cruz@example.com",
        "ana@example.com, leo@example.com",
        "ana@leo@example.com",
        "ana.@example.com",
        "",
    ] {
        assert_eq!(
            input::email(typed),
            Err("Type one whole email address, such as ana@example.com"),
            "{typed}"
        );
    }
    let email = input::email(" Ana.Cruz+court@Example.com ").expect("an address");
    assert_eq!(email.value, "Ana.Cruz+court@Example.com");
    assert_eq!(email.key, "ana.cruz+court@example.com");
    let of_length = |length: usize| {
        let label = "a".repeat(62);
        let host = format!("{label}.{label}.{label}.com");
        format!("{}@{host}", "b".repeat(length - host.len() - 1))
    };
    assert!(input::email(&of_length(254)).is_ok());
    assert!(input::email(&of_length(255)).is_err());
}

#[test]
fn mobile_numbers() {
    let key = |typed| input::mobile(typed).map(|mobile| mobile.key);
    let same = Ok("639171234567".to_owned());
    for typed in [
        "09171234567",
        "0917-123-4567",
        "+63 917 123 4567",
        "+639171234567",
    ] {
        assert_eq!(key(typed), same, "{typed}");
    }
    for typed in [
        "0917123456",
        "091712345678",
        "639171234567",
        "0917 123 456a",
        "+1234567",
        "",
    ] {
        assert!(key(typed).is_err(), "{typed}");
    }
    assert!(key("+12345678").is_ok());
    assert!(key("+123456789012345").is_ok());
    assert!(key("+1234567890123456").is_err());
}

#[test]
fn reference_numbers_and_id_numbers() {
    let number = input::reference_number(" abc-123  def ").expect("a number");
    assert_eq!(number.value, "abc-123 def");
    assert_eq!(number.key, "ABC123DEF");
    assert!(input::reference_number("1 2 3").is_err());
    assert!(input::reference_number(&"1".repeat(40)).is_ok());
    assert!(input::reference_number(&"1".repeat(41)).is_err());
    assert!(input::reference_number("1234#").is_err());

    assert!(input::discount_id("OSCA-12345").is_ok());
    assert!(input::discount_id("12").is_err());
    assert!(input::discount_id("12_34").is_err());
}

/// FR-14: a company name without a TIN is refused and the TIN field says it is needed.
#[test]
fn company_details() {
    assert_eq!(input::tin(""), Err("Type the TIN, 9 to 14 digits"));
    assert_eq!(
        input::tin("123-456-789-00000"),
        Ok("12345678900000".to_owned())
    );
    assert!(input::tin("12345678").is_err());
    assert!(input::tin("123456789012345").is_err());
    assert!(input::company_name("X").is_err());
    assert!(input::company_address("Pasig").is_ok());
}

#[test]
fn typed_amounts() {
    let price = |typed| input::price(typed).map(|price| price.to_string());
    for (typed, expected) in [
        ("400", "400.00"),
        ("400.5", "400.50"),
        ("₱1,200.00", "1200.00"),
        ("1", "1.00"),
        ("100,000", "100000.00"),
    ] {
        assert_eq!(price(typed), Ok(expected.to_owned()));
    }
    for typed in [
        "0.99",
        "100000.01",
        "400,00",
        "4e2",
        "-400",
        "400.005",
        "1_000",
        ".",
        "",
    ] {
        assert!(price(typed).is_err(), "{typed}");
    }
    assert!(input::amount_arrived("0").is_ok());
    assert!(input::amount_arrived("1000000").is_ok());
    assert!(input::amount_arrived("1000000.01").is_err());
}

#[test]
fn a_share_of_a_sale_adds_up_to_the_centavo() {
    for kind in DiscountKind::ALL.iter().copied().map(Some).chain([None]) {
        let sale = amounts(Money::from(800), kind);
        for step in 1..=800 {
            let back = Money::new(step * 70, 2).min(sale.total);
            let part = share_of(&sale, back);
            assert_eq!(part.total, back);
            assert_eq!(part.before_vat - part.discount + part.vat, back);
            assert_eq!(part.vatable_sales + part.vat_exempt_sales + part.vat, back);
            assert!(part.vat >= Money::ZERO);
            assert!(part.vat.is_zero() || !sale.vat.is_zero());
        }
    }
    // Half of a sale is what GV-12 says about one of two hours.
    let sale = amounts(Money::from(800), None);
    let hour = part_lost(&sale, Money::from(400), None);
    assert_eq!(share_of(&sale, Money::from(400)), hour);
}

#[test]
fn a_refund_is_more_than_nothing() {
    let paid = Money::from(400);
    assert_eq!(
        check_refund(paid, Money::ZERO, Money::ZERO),
        Err(RefundProblem::Nothing)
    );
}
