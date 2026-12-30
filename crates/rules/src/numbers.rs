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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SuccessNumber {
    /// A count, or whole percent rounded down. `None` when there was nothing to count.
    pub value: Option<i64>,
    pub reached: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SuccessNumbers {
    /// Goal: 0.
    pub sold_twice: SuccessNumber,
    /// Percent. Goal: 9 of 10 or better.
    pub decided_in_time: SuccessNumber,
    /// Goal: 0.
    pub without_number: SuccessNumber,
    /// Percent. Goal: more than half.
    pub bookings_online: SuccessNumber,
}

pub fn success_numbers(counted: &Counted) -> SuccessNumbers {
    let none = |count: i64| SuccessNumber {
        value: Some(count),
        reached: count == 0,
    };
    let share = |part: i64, whole: i64, reached: bool| SuccessNumber {
        value: (whole > 0).then(|| part * 100 / whole),
        reached: whole > 0 && reached,
    };
    SuccessNumbers {
        sold_twice: none(counted.sold_twice),
        decided_in_time: share(
            counted.decided_in_time,
            counted.decided,
            counted.decided_in_time * 10 >= counted.decided * 9,
        ),
        without_number: none(counted.without_number),
        bookings_online: share(
            counted.bookings_online,
            counted.bookings,
            counted.bookings_online * 2 > counted.bookings,
        ),
    }
}
