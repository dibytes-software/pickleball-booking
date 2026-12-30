//! The golden examples of `requirements.md`, as far as they need no database.
//! The test venue: open 6 AM to 11 PM, ₱300 on weekdays before 4 PM, ₱400 from 4 PM, ₱450 on
//! weekends. 3 March 2027 is a Wednesday.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rules::*;

/// A moment in Manila: "2027-03-03T19:00:00".
fn at(local: &str) -> Timestamp {
    format!("{local}+08:00").parse().expect("a moment")
}

fn hours(day: Date, starts: std::ops::Range<u8>) -> Vec<Timestamp> {
    starts.map(|hour| at_hour(day, hour)).collect()
}

fn peso(text: &str) -> Money {
    text.parse().expect("an amount")
}

fn opening() -> Opening {
    Opening::new([Some((6, 23)); 7]).expect("opening hours")
}

fn prices() -> PriceList {
    let weekday =
        std::array::from_fn(|hour| Some(peso(if hour < 16 { "300.00" } else { "400.00" })));
    PriceList {
        weekday,
        weekend: [Some(peso("450.00")); 24],
        marked: [].into(),
    }
}

const WED: Date = date(2027, 3, 3);
const SAT: Date = date(2027, 3, 6);

/// `[before VAT, discount, VAT, total]`
fn figures(amounts: Amounts) -> [String; 4] {
    let Amounts {
        before_vat,
        discount,
        vat,
        total,
        ..
    } = amounts;
    [before_vat, discount, vat, total].map(|amount| amount.to_string())
}

fn booked(day: Date, starts: std::ops::Range<u8>, kind: Option<DiscountKind>) -> [String; 4] {
    let listed = prices().total(&hours(day, starts)).expect("a price");
    figures(amounts(listed, kind))
}

#[test]
fn gv_01_two_prices_in_one_booking() {
    assert_eq!(
        booked(WED, 15..17, None),
        ["625.00", "0.00", "75.00", "700.00"]
    );
}

#[test]
fn gv_02_no_discount() {
    assert_eq!(
        booked(WED, 19..20, None),
        ["357.14", "0.00", "42.86", "400.00"]
    );
}

#[test]
fn gv_03_senior_citizen_or_pwd() {
    for kind in [DiscountKind::Senior, DiscountKind::Pwd] {
        assert_eq!(
            booked(WED, 19..20, Some(kind)),
            ["357.14", "71.43", "0.00", "285.71"]
        );
    }
}

#[test]
fn gv_04_national_athlete_coach_or_medal_of_valor() {
    for kind in [DiscountKind::Athlete, DiscountKind::Valor] {
        assert_eq!(
            booked(WED, 19..20, Some(kind)),
            ["357.14", "71.43", "34.29", "320.00"]
        );
    }
}

#[test]
fn gv_05_round_once_on_the_total() {
    assert_eq!(
        booked(WED, 19..22, None),
        ["1071.43", "0.00", "128.57", "1200.00"]
    );
}

#[test]
fn gv_06_three_hours_for_a_senior() {
    assert_eq!(
        booked(WED, 19..22, Some(DiscountKind::Senior)),
        ["1071.43", "214.29", "0.00", "857.14"]
    );
}

#[test]
fn gv_07_two_prices_for_an_athlete() {
    assert_eq!(
        booked(WED, 15..17, Some(DiscountKind::Athlete)),
        ["625.00", "125.00", "60.00", "560.00"]
    );
}

#[test]
fn gv_08_weekend() {
    assert_eq!(
        booked(SAT, 19..20, None),
        ["401.79", "0.00", "48.21", "450.00"]
    );
    let friday = date(2027, 3, 5);
    assert_eq!(booked(friday, 19..20, None)[3], "400.00");
}

#[test]
fn gv_09_marked_holiday() {
    let holiday = date(2027, 3, 25);
    let marked = PriceList {
        marked: [holiday].into(),
        ..prices()
    };
    let evening = at_hour(holiday, 19);
    assert_eq!(marked.price(evening), Some(peso("450.00")));
    assert_eq!(prices().price(evening), Some(peso("400.00")));
}

#[test]
fn gv_10_price_change() {
    let evening = hours(WED, 19..20);
    let held = prices().total(&evening);
    let raised = PriceList {
        weekday: [Some(peso("500.00")); 24],
        ..prices()
    };
    assert_eq!(held, Some(peso("400.00")));
    assert_eq!(raised.total(&evening), Some(peso("500.00")));
}

#[test]
fn gv_11_no_card_at_the_door() {
    let full = amounts(peso("400.00"), None);
    assert_eq!(figures(full), ["357.14", "0.00", "42.86", "400.00"]);
    for (kind, paid, more) in [
        (DiscountKind::Senior, "285.71", "114.29"),
        (DiscountKind::Athlete, "320.00", "80.00"),
    ] {
        let discounted = amounts(peso("400.00"), Some(kind));
        assert_eq!(discounted.total, peso(paid));
        assert_eq!(to_pay_without_card(&discounted), peso(more));
    }
}

#[test]
fn gv_12_part_of_a_booking_is_lost() {
    let lost = |kind| {
        let paid = amounts(peso("800.00"), kind);
        (paid.total, part_lost(&paid, peso("400.00"), kind))
    };
    let (paid, back) = lost(None);
    assert_eq!(paid, peso("800.00"));
    assert_eq!(figures(back), ["357.15", "0.00", "42.85", "400.00"]);

    let (paid, back) = lost(Some(DiscountKind::Senior));
    assert_eq!(paid, peso("571.43"));
    assert_eq!((back.total, back.vat), (peso("285.72"), peso("0.00")));
}

#[test]
fn gv_13_hold_ends_at_15_minutes() {
    let ends_at = hold_ends_at(at("2027-03-03T19:00:00"));
    assert_eq!(ends_at, at("2027-03-03T19:15:00"));
    let starts_at = at("2027-03-03T21:00:00");
    let timing = |now| proof_timing(at(now), ends_at, starts_at);
    assert_eq!(timing("2027-03-03T19:14:59"), ProofTiming::InTime);
    assert_eq!(timing("2027-03-03T19:15:00"), ProofTiming::Late);
}

/// Proof for a hold that began at `held_at`.
fn proof(held_at: &str, starts_at: &str, proof_at: &str) -> ProofTiming {
    proof_timing(at(proof_at), hold_ends_at(at(held_at)), at(starts_at))
}

#[test]
fn gv_14_proof_in_time() {
    assert_eq!(
        proof(
            "2027-03-03T19:00:00",
            "2027-03-03T21:00:00",
            "2027-03-03T19:14:59"
        ),
        ProofTiming::InTime
    );
    // Held at 6:50 PM for 7 PM: still in time after play has started.
    assert_eq!(
        proof(
            "2027-03-03T18:50:00",
            "2027-03-03T19:00:00",
            "2027-03-03T19:04:59"
        ),
        ProofTiming::InTime
    );
}

#[test]
fn gv_15_late_proof_claims_the_hours_again() {
    assert_eq!(
        proof(
            "2027-03-03T19:00:00",
            "2027-03-03T21:00:00",
            "2027-03-03T19:17:00"
        ),
        ProofTiming::Late
    );
}

#[test]
fn gv_17_late_proof_after_play_has_started() {
    assert_eq!(
        proof(
            "2027-03-03T18:50:00",
            "2027-03-03T19:00:00",
            "2027-03-03T19:06:00"
        ),
        ProofTiming::PlayStarted
    );
}

fn select(now: &str, hours: &[Timestamp], channel: Channel) -> Result<(), SelectionProblem> {
    check_selection(at(now), &opening(), hours, channel)
}

#[test]
fn gv_18_last_moment() {
    let tonight = hours(WED, 19..20);
    let check = |now, channel| select(now, &tonight, channel);
    assert_eq!(check("2027-03-03T18:59:59", Channel::Online), Ok(()));
    assert_eq!(
        check("2027-03-03T19:00:00", Channel::Online),
        Err(SelectionProblem::Begun)
    );
    assert_eq!(check("2027-03-03T19:59:59", Channel::Counter), Ok(()));
    assert_eq!(prices().total(&tonight), Some(peso("400.00")));
    assert_eq!(
        check("2027-03-03T20:00:00", Channel::Counter),
        Err(SelectionProblem::Ended)
    );
}

#[test]
fn gv_19_how_far_ahead() {
    let check = |day| select("2027-03-01T10:00:00", &hours(day, 19..20), Channel::Online);
    assert_eq!(check(date(2027, 3, 31)), Ok(()));
    assert_eq!(check(date(2027, 4, 1)), Err(SelectionProblem::TooFarAhead));
}

#[test]
fn gv_20_length() {
    let check = |hours: &[Timestamp]| select("2027-03-03T10:00:00", hours, Channel::Online);
    assert_eq!(check(&hours(WED, 18..19)), Ok(()));
    assert_eq!(check(&hours(WED, 18..22)), Ok(()));
    assert_eq!(
        check(&hours(WED, 17..22)),
        Err(SelectionProblem::TooManyHours)
    );
    let apart = [at_hour(WED, 19), at_hour(WED, 21)];
    assert_eq!(check(&apart), Err(SelectionProblem::NotInARow));
}

#[test]
fn gv_21_closing_time() {
    let check = |starts| select("2027-03-03T10:00:00", &hours(WED, starts), Channel::Online);
    assert_eq!(check(22..23), Ok(()));
    assert_eq!(check(22..24), Err(SelectionProblem::Closed));
}

#[test]
fn gv_22_unpaid_holds() {
    let email = |typed| input::email(typed).expect("an email address").key;
    assert_eq!(email("ANA@example.com"), email("ana@example.com"));
    let mobile = |typed| input::mobile(typed).expect("a mobile number").key;
    assert_eq!(mobile("0917 123 4567"), mobile("09171234567"));

    assert!(!too_many_unpaid_holds(1, 1, 1));
    assert!(too_many_unpaid_holds(2, 0, 0));
    assert!(too_many_unpaid_holds(0, 2, 0));
    assert!(!too_many_unpaid_holds(0, 0, 5));
    assert!(too_many_unpaid_holds(0, 0, 6));
}

#[test]
fn gv_23_urgent_mark() {
    let proof_at = at("2027-03-03T17:00:00");
    let far = at("2027-03-03T21:00:00");
    assert!(!is_urgent(proof_at, far, at("2027-03-03T17:10:00")));
    assert!(is_urgent(proof_at, far, at("2027-03-03T17:10:01")));
    let urgent_before = |starts_at| is_urgent(proof_at, at(starts_at), proof_at);
    assert!(!urgent_before("2027-03-03T18:01:00"));
    assert!(urgent_before("2027-03-03T18:00:00"));
    assert!(urgent_before("2027-03-03T16:00:00"));
}

#[test]
fn gv_24_thirty_minute_alert() {
    let due = |proof_at| alert_due_at(at(proof_at), &opening());
    assert_eq!(due("2027-03-03T17:00:00"), Some(at("2027-03-03T17:30:00")));
    assert_eq!(due("2027-03-03T23:30:00"), Some(at("2027-03-04T06:30:00")));
    assert_eq!(due("2027-03-03T22:50:00"), Some(at("2027-03-04T06:20:00")));
    // Decided at 29:59: the moment has not come yet.
    assert!(due("2027-03-03T17:00:00") > Some(at("2027-03-03T17:29:59")));
}

#[test]
fn gv_31_exact_amount() {
    let extra = check_approval(peso("400.00"), peso("400.00"), false, None);
    assert_eq!(extra, Ok(peso("0.00")));
}

#[test]
fn gv_32_too_little() {
    let refused = check_approval(peso("400.00"), peso("300.00"), false, None);
    assert_eq!(refused, Err(ApprovalProblem::TooLittle));
}

#[test]
fn gv_33_too_much() {
    let extra = check_approval(peso("400.00"), peso("500.00"), false, None);
    assert_eq!(extra, Ok(peso("100.00")));
}

#[test]
fn gv_34_reused_reference_number() {
    let key = |typed| input::reference_number(typed).expect("a number").key;
    assert_eq!(key("1234 567 890123"), key("1234567890123"));
    assert_ne!(key("1234 567 890124"), key("1234567890123"));
    assert_eq!(words::short_date(date(2026, 12, 3)), "3 Dec");

    let due = peso("400.00");
    let approve = |used_before, reason| check_approval(due, due, used_before, reason);
    assert_eq!(approve(true, None), Err(ApprovalProblem::ReasonNeeded));
    assert!(approve(true, Some("Two courts, one transfer")).is_ok());
    assert!(approve(false, None).is_ok());
}

#[test]
fn gv_36_the_second_clerk_sees_who_decided() {
    assert_eq!(
        words::already_decided(true, "Ben", at("2027-03-03T17:12:00")),
        "Already approved by Ben, 5:12 PM"
    );
}

#[test]
fn gv_40_date_at_midnight() {
    assert_eq!(day_of(at("2027-01-31T23:59:59")), date(2027, 1, 31));
    assert_eq!(day_of(at("2027-02-01T00:00:00")), date(2027, 2, 1));
}

#[test]
fn gv_42_the_switch() {
    // Only the certificate number is in: nothing has been confirmed.
    assert!(!makes_invoice(None, at("2027-03-03T14:00:00")));
    let confirmed_at = Some(at("2027-03-03T14:00:00"));
    assert!(!makes_invoice(confirmed_at, at("2027-03-03T13:59:59")));
    assert!(makes_invoice(confirmed_at, at("2027-03-03T14:00:00")));
}

#[test]
fn gv_43_paper_sale_during_an_outage() {
    let yesterday = hours(WED, 19..20);
    let typed_in = "2027-03-04T09:00:00";
    assert_eq!(select(typed_in, &yesterday, Channel::Paper), Ok(()));
    assert_eq!(
        select(typed_in, &yesterday, Channel::Counter),
        Err(SelectionProblem::Ended)
    );
    assert_eq!(words::cited_paper("000124", WED), "000124 of 3 March 2027");
}

#[test]
fn gv_44_full_refund() {
    let paid = amounts(peso("400.00"), None);
    let credit_memo = part_lost(&paid, peso("0.00"), None);
    assert_eq!(credit_memo, paid);
    assert_eq!(figures(credit_memo), ["357.14", "0.00", "42.86", "400.00"]);

    assert_eq!(
        check_refund(paid.total, peso("0.00"), peso("400.00")),
        Ok(())
    );
    assert_eq!(
        check_refund(paid.total, peso("400.00"), peso("0.01")),
        Err(RefundProblem::TooMuch)
    );
}

/// What Ben reads when he scans Ana's code at `now`.
fn scan(now: &str, booking: &AtTheDoor) -> String {
    at_the_door(at(now), Some(booking)).sentence()
}

const ANA: AtTheDoor = AtTheDoor {
    court: "Court 2",
    name: "Ana",
    hours: &[],
    approved: true,
    code_replaced: false,
    checked_in: None,
    card_to_see: None,
};

#[test]
fn gv_46_counts_once() {
    let evening = hours(WED, 19..20);
    let ana = AtTheDoor {
        hours: &evening,
        ..ANA
    };
    let paid = "Court 2, 7 to 8 PM, Ana, paid";
    assert_eq!(scan("2027-03-03T18:52:00", &ana), paid);
    let again = AtTheDoor {
        checked_in: Some((at("2027-03-03T18:52:00"), "Ben")),
        ..ana
    };
    assert_eq!(
        scan("2027-03-03T18:55:00", &again),
        "Already checked in at 6:52 PM by Ben"
    );
    // Undone, so there is no check-in any more.
    assert_eq!(scan("2027-03-03T18:56:00", &ana), paid);
    assert_eq!(scan("2027-03-03T19:59:59", &ana), paid);
    assert_eq!(
        scan("2027-03-03T20:00:00", &ana),
        "This booking ended at 8 PM"
    );
}

#[test]
fn gv_47_not_valid() {
    let evening = hours(WED, 19..20);
    let ana = AtTheDoor {
        hours: &evening,
        ..ANA
    };
    assert_eq!(
        scan("2027-03-02T19:00:00", &ana),
        "This is for Wed 3 Mar, 7 PM"
    );
    let in_time = "2027-03-03T18:52:00";
    let not_approved = AtTheDoor {
        approved: false,
        ..ana
    };
    assert_eq!(scan(in_time, &not_approved), "Not approved");
    let moved = AtTheDoor {
        code_replaced: true,
        ..ana
    };
    assert_eq!(scan(in_time, &moved), "This code was replaced");
    assert_eq!(at_the_door(at(in_time), None).sentence(), "Not found");
}

#[test]
fn gv_48_did_not_come() {
    let starts_at = at("2027-03-03T19:00:00");
    assert!(can_mark_missed(starts_at, at("2027-03-03T19:20:00")));
    assert!(!can_mark_missed(starts_at, at("2027-03-03T18:59:00")));
}

#[test]
fn gv_49_move() {
    let now = at("2027-03-03T10:00:00");
    let check = |hours: &[Timestamp]| check_move(now, &opening(), 1, hours);
    assert_eq!(check(&hours(SAT, 19..20)), Ok(()));
    assert_eq!(
        check(&hours(SAT, 19..21)),
        Err(SelectionProblem::OtherLength)
    );
}

#[test]
fn gv_51_lock() {
    let now = at("2027-03-03T10:00:00");
    assert_eq!(after_wrong_password(3, now), (4, None));
    assert_eq!(login_state(None, now), LoginState::Open);

    let until = at("2027-03-03T10:15:00");
    assert_eq!(after_wrong_password(4, now), (0, Some(until)));
    let after = |now| login_state(Some(until), at(now));
    assert_eq!(after("2027-03-03T10:14:59"), LoginState::Locked { until });
    assert_eq!(after("2027-03-03T10:15:00"), LoginState::Open);
}

#[test]
fn gv_52_age_and_time_limits() {
    let due = |now| password_due(at("2027-03-01T15:00:00"), at(now));
    assert!(!due("2027-03-30T23:59:59"));
    assert!(due("2027-03-31T00:00:00"));

    let signed_in_at = at("2027-03-03T08:00:00");
    let over = |last_used, now| session_over(signed_in_at, at(last_used), at(now));
    assert!(!over("2027-03-03T14:00:00", "2027-03-03T14:59:59"));
    assert!(over("2027-03-03T14:00:00", "2027-03-03T15:00:00"));
    assert!(!over("2027-03-03T19:59:58", "2027-03-03T19:59:59"));
    assert!(over("2027-03-03T19:59:59", "2027-03-03T20:00:00"));
}

/// Value and whether the goal is reached, by the name of the number.
fn success(name: &str, counted: Counted) -> (String, Option<bool>) {
    let numbers = success_numbers(&counted);
    let number = numbers.into_iter().find(|number| number.name == name);
    let number = number.expect("a success number");
    (number.value, number.reached)
}

#[test]
fn gv_53_success_numbers() {
    let waited = |decided_at| {
        let proof_at = at("2027-03-03T17:00:00");
        is_checked_in_time(proof_at, at(decided_at), &opening())
    };
    assert!(waited("2027-03-03T17:10:00"));
    assert!(!waited("2027-03-03T17:10:01"));

    let decided = |decided_in_time| {
        let counted = Counted {
            decided: 10,
            decided_in_time,
            ..Counted::default()
        };
        success("decided_in_time", counted)
    };
    assert_eq!(decided(9), ("90%".to_owned(), Some(true)));
    assert_eq!(decided(8), ("80%".to_owned(), Some(false)));

    let online = |bookings_online| {
        let counted = Counted {
            bookings: 10,
            bookings_online,
            ..Counted::default()
        };
        success("booked_online", counted)
    };
    assert_eq!(online(5), ("50%".to_owned(), Some(false)));
    assert_eq!(online(6), ("60%".to_owned(), Some(true)));

    let one_missing = Counted {
        without_number: 1,
        ..Counted::default()
    };
    let missing = success("without_number", one_missing);
    assert_eq!(missing, ("1".to_owned(), Some(false)));
    let twice = success("no_double_booking", one_missing);
    assert_eq!(twice, ("0".to_owned(), Some(true)));
}

#[test]
fn gv_54_closing_totals() {
    use PaymentMethod::{Bank, Cash, Gcash, Maya};
    let row = |method, came_in, went_out| MethodTotal {
        method,
        came_in: peso(came_in),
        went_out: peso(went_out),
    };
    let totals = closing_totals(&[
        row(Cash, "400.00", "0.00"),
        row(Gcash, "400.00", "0.00"),
        row(Cash, "400.00", "0.00"),
        row(Maya, "320.00", "0.00"),
        row(Gcash, "285.71", "0.00"),
        row(Cash, "700.00", "0.00"),
        row(Gcash, "0.00", "400.00"),
    ]);
    let expected = ClosingTotals {
        methods: vec![
            row(Cash, "1500.00", "0.00"),
            row(Gcash, "685.71", "400.00"),
            row(Maya, "320.00", "0.00"),
            row(Bank, "0.00", "0.00"),
        ],
        came_in: peso("2505.71"),
        went_out: peso("400.00"),
        net: peso("2105.71"),
    };
    assert_eq!(totals, expected);
}

#[test]
fn gv_57_last_day_of_keeping() {
    let ran_out = day_of(hold_ends_at(at("2027-03-01T19:00:00")));
    assert_eq!(keep_until(Kept::UnpaidHold, ran_out), date(2027, 3, 31));
    assert_eq!(
        keep_until(Kept::PrivateDetails, date(2027, 8, 31)),
        date(2028, 2, 29)
    );
    assert_eq!(
        keep_until(Kept::TaxRecord, date(2027, 3, 2)),
        date(2037, 12, 31)
    );

    // The clean-up asks the other way round: does the row survive tonight?
    let survives = |what, day, tonight| day >= kept_since(what, tonight);
    assert!(survives(Kept::UnpaidHold, ran_out, date(2027, 3, 31)));
    assert!(!survives(Kept::UnpaidHold, ran_out, date(2027, 4, 1)));
    let played = date(2027, 8, 31);
    assert!(survives(Kept::PrivateDetails, played, date(2028, 2, 29)));
    assert!(!survives(Kept::PrivateDetails, played, date(2028, 3, 1)));
    let sold = date(2027, 3, 2);
    assert!(survives(Kept::TaxRecord, sold, date(2037, 12, 31)));
    assert!(!survives(Kept::TaxRecord, sold, date(2038, 1, 1)));
}
