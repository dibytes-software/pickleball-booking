//! The four success numbers (GV-53).

use serde::Serialize;

/// What was counted in the period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counted {
    /// Court hours sold twice.
    pub sold_twice: i64,
    /// Payments decided, and those of them for which [`crate::is_checked_in_time`] holds.
    pub decided: i64,
    pub decided_in_time: i64,
    /// Paid bookings that have neither an emailed invoice nor a paper number.
    pub without_number: i64,
    pub bookings: i64,
    pub bookings_online: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SuccessNumber {
    pub name: &'static str,
    /// A count, or whole percent rounded down.
    pub value: String,
    pub goal: &'static str,
    /// `None` when there was nothing to count.
    pub reached: Option<bool>,
}

/// In the order of the goals table.
pub fn success_numbers(counted: &Counted) -> [SuccessNumber; 4] {
    let none = |name, count: i64| SuccessNumber {
        name,
        value: count.to_string(),
        goal: "0",
        reached: Some(count == 0),
    };
    let share = |name, part: i64, whole: i64, goal, reached: bool| SuccessNumber {
        name,
        value: match whole {
            0 => "nothing to count yet".to_owned(),
            _ => format!("{}%", part * 100 / whole),
        },
        goal,
        reached: (whole != 0).then_some(reached),
    };
    let Counted {
        decided,
        decided_in_time,
        bookings,
        bookings_online,
        ..
    } = *counted;
    [
        none("no_double_booking", counted.sold_twice),
        share(
            "decided_in_time",
            decided_in_time,
            decided,
            "9 of 10 or better",
            decided_in_time * 10 >= decided * 9,
        ),
        none("without_number", counted.without_number),
        share(
            "booked_online",
            bookings_online,
            bookings,
            "more than half",
            bookings_online * 2 > bookings,
        ),
    ]
}
