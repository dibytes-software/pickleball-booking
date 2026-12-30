//! Days and hours of the venue.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};

/// ponytail: Manila as a fixed +8, as it has been since 1990. If a law brings back summer time,
/// look the zone up by its name.
const MANILA: Offset = Offset::constant(8);

pub(crate) const HOUR: SignedDuration = SignedDuration::from_hours(1);

pub(crate) fn local(at: Timestamp) -> DateTime {
    MANILA.to_datetime(at)
}

/// The day in Manila. An invoice carries the day of its approval (GV-40).
pub fn day_of(at: Timestamp) -> Date {
    local(at).date()
}

/// The moment an hour of the day begins, 0 to 24. 24 is midnight at the end of that day.
/// A day beyond the end of the calendar becomes its end, so that a silly link cannot stop the app.
pub fn at_hour(day: Date, hour: u8) -> Timestamp {
    MANILA
        .to_timestamp(day.to_datetime(Time::midnight()))
        .and_then(|midnight| midnight.saturating_add(SignedDuration::from_hours(hour.into())))
        .unwrap_or(Timestamp::MAX)
}
