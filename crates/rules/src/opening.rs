//! Opening hours, and the two waiting times that count them only (GV-24, GV-53).

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::day::HOUR;
use crate::{at_hour, day_of};

const ALERT_AFTER: SignedDuration = SignedDuration::from_mins(30);
const IN_TIME: SignedDuration = SignedDuration::from_mins(10);

/// Opening hours for each day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Opening {
    days: [Option<(u8, u8)>; 7],
}

impl Opening {
    /// Monday first, `(opens, closes)`, `None` for a closed day. Closing at 24 is midnight.
    /// The answer is `None` when a day does not close after it opens.
    pub fn new(days: [Option<(u8, u8)>; 7]) -> Option<Self> {
        days.iter()
            .flatten()
            .all(|&(opens, closes)| opens < closes && closes <= 24)
            .then_some(Self { days })
    }

    /// `(opens, closes)` of this day.
    pub fn hours(&self, day: Date) -> Option<(u8, u8)> {
        self.days[day.weekday().to_monday_zero_offset() as usize]
    }

    fn span(&self, day: Date) -> Option<(Timestamp, Timestamp)> {
        let (opens, closes) = self.hours(day)?;
        Some((at_hour(day, opens), at_hour(day, closes)))
    }

    pub fn is_open(&self, at: Timestamp) -> bool {
        self.span(day_of(at))
            .is_some_and(|(opens, closes)| (opens..closes).contains(&at))
    }

    /// The list of the day leaves one hour before opening (FR-58).
    pub fn morning_list_at(&self, day: Date) -> Option<Timestamp> {
        self.span(day).map(|(opens, _)| opens - HOUR)
    }

    /// How much of the time between two moments the venue was open.
    pub fn open_time(&self, from: Timestamp, to: Timestamp) -> SignedDuration {
        day_of(from)
            .series(1.day())
            .take_while(|day| *day <= day_of(to))
            .filter_map(|day| self.span(day))
            .map(|(opens, closes)| closes.min(to).duration_since(opens.max(from)))
            .filter(|open| open.is_positive())
            .sum()
    }
}

/// When the owner hears that a payment still waits: after 30 open minutes.
/// `None` when the venue never opens.
pub fn alert_due_at(proof_at: Timestamp, opening: &Opening) -> Option<Timestamp> {
    let mut left = ALERT_AFTER;
    // Eight days hold every weekday whole, also when the proof came late on the only open one.
    let days = day_of(proof_at).series(1.day()).take(8);
    for (opens, closes) in days.filter_map(|day| opening.span(day)) {
        let from = opens.max(proof_at);
        let open = closes.duration_since(from);
        if open >= left {
            return Some(from + left);
        }
        left -= open.max(SignedDuration::ZERO);
    }
    None
}

/// Counts as "checked within 10 minutes". Hours when the venue is closed do not count (A-116).
pub fn is_checked_in_time(proof_at: Timestamp, decided_at: Timestamp, opening: &Opening) -> bool {
    opening.open_time(proof_at, decided_at) <= IN_TIME
}
