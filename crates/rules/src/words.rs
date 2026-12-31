//! Days, times and amounts in words. Every page, email and paper uses these, so they read the same.

use jiff::Timestamp;
use jiff::civil::Date;

use crate::day::{HOUR, local};
use crate::money::two_places;
use crate::{Money, day_of};

/// A moment: "5:12 PM".
pub fn time(at: Timestamp) -> String {
    local(at).strftime("%-I:%M %p").to_string()
}

/// In spreadsheet files, so that they sort: "2027-03-02 17:12:00".
pub fn day_and_time(at: Timestamp) -> String {
    local(at).strftime("%Y-%m-%d %H:%M:%S").to_string()
}

/// The start of a court hour: "7 PM".
pub fn hour(starts_at: Timestamp) -> String {
    local(starts_at).strftime("%-I %p").to_string()
}

/// The end of a court hour: "8 PM", or "midnight".
pub fn end(ends_at: Timestamp) -> String {
    if local(ends_at).hour() == 0 {
        "midnight".to_owned()
    } else {
        hour(ends_at)
    }
}

/// From the first start to the last end: "7 to 8 PM", "11 AM to 1 PM", "10 PM to midnight".
pub fn from_to(starts_at: Timestamp, ends_at: Timestamp) -> String {
    let (from, to) = (hour(starts_at), end(ends_at));
    match from.split_once(' ') {
        // "7 PM to 8 PM" says PM once.
        Some((number, half_day)) if to.ends_with(half_day) => format!("{number} to {to}"),
        _ => format!("{from} to {to}"),
    }
}

/// The hours of a booking, given the moments they begin: "7 to 8 PM". If a block took one out of
/// the middle: "5 to 6 PM and 8 to 9 PM".
pub fn hours(starts: &[Timestamp]) -> String {
    let rows = starts.chunk_by(|one, next| next.duration_since(*one) == HOUR);
    let parts: Vec<String> = rows
        .map(|row| from_to(row[0], row[row.len() - 1] + HOUR))
        .collect();
    parts.join(" and ")
}

/// "Wed 3 Mar"
pub fn day(date: Date) -> String {
    date.strftime("%a %-d %b").to_string()
}

/// "Wed 3 Mar, 7 PM"
pub fn day_hour(starts_at: Timestamp) -> String {
    format!("{}, {}", day(day_of(starts_at)), hour(starts_at))
}

/// "Sat 6 Mar, 7 to 8 PM"
pub fn day_hours(starts: &[Timestamp]) -> String {
    match starts.first() {
        Some(first) => format!("{}, {}", day(day_of(*first)), hours(starts)),
        None => String::new(),
    }
}

/// "3 Dec"
pub fn short_date(date: Date) -> String {
    date.strftime("%-d %b").to_string()
}

/// On pages, where the year matters: "Wed 3 Mar 2027"
pub fn day_with_year(date: Date) -> String {
    date.strftime("%a %-d %b %Y").to_string()
}

/// On papers: "3 March 2027".
pub fn long_date(date: Date) -> String {
    date.strftime("%-d %B %Y").to_string()
}

/// How an invoice cites the paper one: "000124 of 3 March 2027" (GV-43).
pub fn cited_paper(number: &str, date: Date) -> String {
    format!("{number} of {}", long_date(date))
}

/// The second of two clerks sees this: "Already approved by Ben, 5:12 PM" (GV-36).
pub fn already_decided(approved: bool, by: &str, at: Timestamp) -> String {
    let decision = if approved { "approved" } else { "rejected" };
    format!("Already {decision} by {by}, {}", time(at))
}

/// "₱1,200.00"
pub fn pesos(amount: Money) -> String {
    let fixed = two_places(amount.abs()).to_string();
    let (whole, centavos) = fixed.split_once('.').unwrap_or((fixed.as_str(), "00"));
    let minus = if amount < Money::ZERO { "-" } else { "" };
    format!("{minus}₱{}.{centavos}", thousands(whole))
}

/// "1200" to "1,200"
pub(crate) fn thousands(digits: &str) -> String {
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// "123456789000" to "123-456-789-000": three groups of three, then the branch code.
pub fn tin(digits: &str) -> String {
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if matches!(place, 3 | 6 | 9) {
            text.push('-');
        }
        text.push(digit);
    }
    text
}
