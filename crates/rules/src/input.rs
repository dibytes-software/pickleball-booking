//! "What each field accepts". Each check returns the cleaned value, or a sentence that says what to
//! fix. An empty field gets the same sentence, so leave out the check where a field is optional.

use std::ops::RangeInclusive;

use crate::{Money, words};

pub type Checked<T> = Result<T, &'static str>;

/// What the person typed, and the form in which two of them are compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyed {
    pub value: String,
    pub key: String,
}

/// Drops spaces and dashes, also the special ones that come along when someone pastes.
pub(crate) fn without_fillers(typed: &str) -> String {
    let is_dash = |sign: char| matches!(sign, '-' | '\u{2010}'..='\u{2015}');
    typed
        .chars()
        .filter(|sign| !sign.is_whitespace() && !is_dash(*sign))
        .collect()
}

fn all_digits(text: &str) -> bool {
    text.bytes().all(|sign| sign.is_ascii_digit())
}

fn one_line(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One line of text. Line breaks and double spaces become one space.
pub fn text(typed: &str, length: RangeInclusive<usize>, fix: &'static str) -> Checked<String> {
    let value = one_line(typed);
    if length.contains(&value.chars().count()) && !value.contains(char::is_control) {
        Ok(value)
    } else {
        Err(fix)
    }
}

pub fn name(typed: &str) -> Checked<String> {
    text(typed, 2..=80, "Type a name with 2 to 80 characters")
}

/// Key: small letters.
pub fn email(typed: &str) -> Checked<Keyed> {
    let value = typed.trim();
    let whole = value
        .split_once('@')
        .is_some_and(|(mailbox, host)| is_mailbox(mailbox) && is_host(host));
    if whole && value.len() <= 254 {
        Ok(Keyed {
            value: value.to_owned(),
            key: value.to_ascii_lowercase(),
        })
    } else {
        Err("Type one whole email address, such as ana@example.com")
    }
}

fn is_mailbox(text: &str) -> bool {
    let allowed = |sign: u8| sign.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&sign);
    let is_part = |part: &str| !part.is_empty() && part.bytes().all(allowed);
    text.len() <= 64 && text.split('.').all(is_part)
}

fn is_host(text: &str) -> bool {
    let allowed = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'-';
    let is_part = |part: &str| {
        (1..=63).contains(&part.len())
            && part.bytes().all(allowed)
            && !part.starts_with('-')
            && !part.ends_with('-')
    };
    text.contains('.') && text.split('.').all(is_part)
}

/// Key: digits with the country code, so that 0917 and +63 917 are the same phone.
pub fn mobile(typed: &str) -> Checked<Keyed> {
    let value = without_fillers(typed);
    let key = if let Some(digits) = value.strip_prefix('+') {
        (8..=15).contains(&digits.len()).then(|| digits.to_owned())
    } else {
        let digits = value.strip_prefix("09").filter(|rest| rest.len() == 9);
        digits.map(|rest| format!("639{rest}"))
    };
    match key.filter(|key| all_digits(key)) {
        Some(key) => Ok(Keyed { value, key }),
        None => Err("Type a mobile number such as 0917 123 4567, or + and the country code first"),
    }
}

/// Key: letters and digits, capital. The value keeps the spaces, as the wallet shows them.
pub fn reference_number(typed: &str) -> Checked<Keyed> {
    let value = one_line(typed);
    let key = without_fillers(&value).to_ascii_uppercase();
    let fits = (4..=40).contains(&key.len()) && value.chars().count() <= 80;
    if fits && key.bytes().all(|sign| sign.is_ascii_alphanumeric()) {
        Ok(Keyed { value, key })
    } else {
        Err("Type the reference number from your receipt, 4 to 40 letters and digits")
    }
}

pub fn discount_id(typed: &str) -> Checked<String> {
    let value = typed.trim();
    let allowed = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'-';
    if (3..=40).contains(&value.len()) && value.bytes().all(allowed) {
        Ok(value.to_owned())
    } else {
        Err("Type the ID number on the card, 3 to 40 letters, digits and dashes")
    }
}

/// An invoice in a company's name needs name, address and TIN. A booking with a legal discount
/// cannot have one (FR-14).
pub const COMPANY_OR_DISCOUNT: &str = "Choose a company name or a legal discount, not both";

pub fn company_name(typed: &str) -> Checked<String> {
    text(typed, 2..=120, "Type the company name, 2 to 120 characters")
}

pub fn company_address(typed: &str) -> Checked<String> {
    text(
        typed,
        5..=200,
        "Type the company address, 5 to 200 characters",
    )
}

/// Digits only. [`words::tin`] puts the dashes back.
pub fn tin(typed: &str) -> Checked<String> {
    let value = without_fillers(typed);
    if (9..=14).contains(&value.len()) && all_digits(&value) {
        Ok(value)
    } else {
        Err("Type the TIN, 9 to 14 digits")
    }
}

/// The number on a paper invoice, such as 000124, as it was typed. The database compares it without the zeros in front
/// and without letter case (`paper_key`).
pub fn paper_number(typed: &str) -> Checked<String> {
    let value = typed.trim();
    let allowed = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'-';
    if (1..=20).contains(&value.len()) && value.bytes().all(allowed) {
        Ok(value.to_owned())
    } else {
        Err("Type the number on the paper invoice, 1 to 20 letters, digits and dashes")
    }
}

/// The price of one hour.
pub fn price(typed: &str) -> Checked<Money> {
    pesos(typed, 1..=100_000).ok_or("Type a price from ₱1.00 to ₱100,000.00")
}

pub fn amount_arrived(typed: &str) -> Checked<Money> {
    pesos(typed, 0..=1_000_000).ok_or("Type an amount from ₱0.00 to ₱1,000,000.00")
}

/// "400", "400.5" and "₱1,200.00" are fine. A comma only separates thousands: "400,00" is refused,
/// because it is not 40,000.
fn pesos(typed: &str, range: RangeInclusive<i64>) -> Option<Money> {
    let bare: String = typed
        .chars()
        .filter(|sign| !sign.is_whitespace() && *sign != '₱')
        .collect();
    let (whole, centavos) = bare.split_once('.').unwrap_or((bare.as_str(), ""));
    let digits = whole.replace(',', "");
    let well_formed = (1..=9).contains(&digits.len())
        && all_digits(&digits)
        && centavos.len() <= 2
        && all_digits(centavos)
        && (!whole.contains(',') || whole == words::thousands(&digits));
    if !well_formed {
        return None;
    }
    let money: Money = format!("{digits}.{centavos:0<2}").parse().ok()?;
    let in_range = Money::from(*range.start()) <= money && money <= Money::from(*range.end());
    in_range.then_some(money)
}

/// A reason or a note.
pub fn reason(typed: &str) -> Checked<String> {
    text(typed, 5..=300, "Write a reason with 5 to 300 characters")
}

/// Shorter than other reasons may be, because the agreed scenario SC-15 types "rain".
pub fn block_reason(typed: &str) -> Checked<String> {
    text(typed, 2..=300, "Write a reason with 2 to 300 characters")
}

/// Never trimmed or changed: every character counts.
pub fn password(typed: &str) -> Checked<&str> {
    if typed.chars().count() >= 12 {
        Ok(typed)
    } else {
        Err("Choose a password with at least 12 characters")
    }
}
