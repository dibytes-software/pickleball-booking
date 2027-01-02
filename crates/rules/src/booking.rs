//! Choosing hours, holding them, and what late proof does.

use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::day::{HOUR, local};
use crate::{Opening, day_of, word_enum};

pub const MOST_HOURS: usize = 4;
pub const DAYS_AHEAD: i64 = 30;
pub const HOLD_MINUTES: i64 = 15;
/// Unpaid holds at a time for the same email, and for the same mobile number.
pub const HOLDS_PER_PERSON: i64 = 2;
/// Unpaid holds at a time for one internet connection.
pub const HOLDS_PER_CONNECTION: i64 = 6;
/// Court hours at a time that wait for money or for a clerk, unpaid and unchecked together, for the same email, and for
/// the same mobile number.
pub const OPEN_HOURS_PER_PERSON: i64 = 8;
/// The same for one internet connection.
pub const OPEN_HOURS_PER_CONNECTION: i64 = 24;

/// The same for everybody together, on one day of play: three quarters of its court hours. So made-up proofs from many
/// connections never take a whole day. A small venue has to leave room for what one person may have.
pub fn most_open_hours_of_a_day(court_hours: i64) -> i64 {
    (court_hours * 3 / 4).max(OPEN_HOURS_PER_PERSON)
}

word_enum! {
    /// How a booking comes in.
    Channel {
        Online = "online",
        /// A walk-in, or a move: the hour that is running can still be sold.
        Counter = "counter",
        /// A sale written on paper during an outage and typed in later: past hours are allowed.
        Paper = "paper",
    }
}

/// Why these hours cannot be booked. The text is for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SelectionProblem {
    #[error("Choose at least one hour")]
    NoHours,
    #[error("A booking has at most 4 hours")]
    TooManyHours,
    #[error("A booking starts on the hour")]
    NotOnTheHour,
    #[error("Choose hours in a row")]
    NotInARow,
    #[error("Choose hours on one day")]
    NotOneDay,
    #[error("The venue is closed at that time")]
    Closed,
    #[error("This hour has already started")]
    Begun,
    #[error("This hour has already ended")]
    Ended,
    #[error("You can book up to 30 days ahead")]
    TooFarAhead,
    #[error("The new time needs the same number of hours")]
    OtherLength,
}

/// Checks everything about the chosen hours except whether the court is free (GV-18 to GV-21).
/// `hours` are the moments the hours begin, in order of time.
pub fn check_selection(
    now: Timestamp,
    opening: &Opening,
    hours: &[Timestamp],
    channel: Channel,
) -> Result<(), SelectionProblem> {
    let first = *hours.first().ok_or(SelectionProblem::NoHours)?;
    if hours.len() > MOST_HOURS {
        return Err(SelectionProblem::TooManyHours);
    }
    // Manila is a whole number of hours away from UTC.
    let on_the_hour = |hour: &Timestamp| hour.as_nanosecond() % HOUR.as_nanos() == 0;
    if !hours.iter().all(on_the_hour) {
        return Err(SelectionProblem::NotOnTheHour);
    }
    let in_a_row = |pair: &[Timestamp]| pair[1].duration_since(pair[0]) == HOUR;
    if !hours.windows(2).all(in_a_row) {
        return Err(SelectionProblem::NotInARow);
    }
    let day = day_of(first);
    if hours.iter().any(|hour| day_of(*hour) != day) {
        return Err(SelectionProblem::NotOneDay);
    }
    let (opens, closes) = opening.hours(day).ok_or(SelectionProblem::Closed)?;
    let is_open = |hour: &Timestamp| (opens..closes).contains(&(local(*hour).hour() as u8));
    if !hours.iter().all(is_open) {
        return Err(SelectionProblem::Closed);
    }
    match channel {
        Channel::Online if now >= first => return Err(SelectionProblem::Begun),
        Channel::Counter if now.duration_since(first) >= HOUR => {
            return Err(SelectionProblem::Ended);
        }
        _ => {}
    }
    if day > day_of(now).saturating_add(DAYS_AHEAD.days()) {
        return Err(SelectionProblem::TooFarAhead);
    }
    Ok(())
}

/// A move keeps the number of hours (FR-32). Staff do it, so the rules of the counter hold.
pub fn check_move(
    now: Timestamp,
    opening: &Opening,
    hours_before: usize,
    hours: &[Timestamp],
) -> Result<(), SelectionProblem> {
    if hours.len() != hours_before {
        return Err(SelectionProblem::OtherLength);
    }
    check_selection(now, opening, hours, Channel::Counter)
}

/// At exactly this moment the hold is over and the hours are free: `now >= hold_ends_at` (GV-13).
pub fn hold_ends_at(held_at: Timestamp) -> Timestamp {
    held_at + SignedDuration::from_mins(HOLD_MINUTES)
}

/// Whether one more unpaid hold is refused, given how many run now (GV-22).
pub fn too_many_unpaid_holds(same_email: i64, same_mobile: i64, same_connection: i64) -> bool {
    same_email >= HOLDS_PER_PERSON
        || same_mobile >= HOLDS_PER_PERSON
        || same_connection >= HOLDS_PER_CONNECTION
}

/// "When proof arrives" in the diagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofTiming {
    /// Payment to check. The hours stay taken.
    InTime,
    /// Claim the hours again. Free: payment to check. Taken: to settle, "Paid, slot gone".
    Late,
    /// To settle, "Paid, slot gone", even if the court is empty.
    PlayStarted,
}

pub fn proof_timing(
    proof_at: Timestamp,
    hold_ends_at: Timestamp,
    starts_at: Timestamp,
) -> ProofTiming {
    if proof_at < hold_ends_at {
        ProofTiming::InTime
    } else if proof_at < starts_at {
        ProofTiming::Late
    } else {
        ProofTiming::PlayStarted
    }
}

/// "Did not come" can be marked once play has started (GV-48).
pub fn can_mark_missed(starts_at: Timestamp, now: Timestamp) -> bool {
    now >= starts_at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gv_22_a_quarter_of_the_day_stays_free() {
        // 5 courts for 17 hours, one court for 8, and a day on which the venue is closed.
        let most = [85, 8, 0].map(most_open_hours_of_a_day);
        assert_eq!(most, [63, 8, 8]);
    }
}
