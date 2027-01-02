//! Days and hours of the venue.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{self, TimeZone};
use jiff::{SignedDuration, Timestamp, ToSpan};

/// With every change that a law has made, as it was known when this program was built. It needs no files of the computer.
static MANILA: TimeZone = tz::get!("Asia/Manila");

pub(crate) const HOUR: SignedDuration = SignedDuration::from_hours(1);

/// What the clocks in Manila show at this moment.
pub fn local(at: Timestamp) -> DateTime {
    MANILA.to_datetime(at)
}

/// The day in Manila. An invoice carries the day of its approval (GV-40).
pub fn day_of(at: Timestamp) -> Date {
    local(at).date()
}

/// The moment an hour of the day begins, 0 to 24. 24 is midnight at the end of that day.
/// A day beyond the end of the calendar becomes its end, so that a silly link cannot stop the app.
pub fn at_hour(day: Date, hour: u8) -> Timestamp {
    day.to_datetime(Time::midnight())
        .checked_add(i64::from(hour).hours())
        .and_then(|shown| MANILA.to_timestamp(shown))
        .unwrap_or(Timestamp::MAX)
}
