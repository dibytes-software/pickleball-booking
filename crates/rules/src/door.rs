//! The answer at the door (GV-46, GV-47).

use jiff::Timestamp;

use crate::day::HOUR;
use crate::{DiscountKind, day_of, words};

/// What the app knows about the booking behind a scanned or typed code.
#[derive(Debug, Clone, Copy)]
pub struct AtTheDoor<'a> {
    /// As people say it: "Court 2".
    pub court: &'a str,
    pub name: &'a str,
    /// The moments its hours begin, in order of time. Empty when it has lost its court.
    pub hours: &'a [Timestamp],
    /// False for a payment to check, a rejected one and a reversed approval.
    pub approved: bool,
    /// The scanned code is from before a move.
    pub code_replaced: bool,
    /// When, and by whom.
    pub checked_in: Option<(Timestamp, &'a str)>,
    /// The legal discount, as long as nobody has looked at the card.
    pub card_to_see: Option<DiscountKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoorAnswer {
    /// The only answer that counts as a check-in.
    In {
        court: String,
        /// "7 to 8 PM"
        hours: String,
        name: String,
    },
    /// Everything fits, but look at this card first. Without it the player pays the difference.
    Card {
        kind: DiscountKind,
    },
    AlreadyIn {
        at: Timestamp,
        by: String,
    },
    WrongDay {
        starts_at: Timestamp,
    },
    Ended {
        ends_at: Timestamp,
    },
    Replaced,
    NotApproved,
    NotFound,
}

/// `None` is a code that nobody knows. A booking that was marked "did not come" is still paid, so
/// it is answered like any other.
pub fn at_the_door(now: Timestamp, booking: Option<&AtTheDoor>) -> DoorAnswer {
    let Some(booking) = booking else {
        return DoorAnswer::NotFound;
    };
    if booking.code_replaced {
        return DoorAnswer::Replaced;
    }
    let (true, Some(&starts_at), Some(&last)) = (
        booking.approved,
        booking.hours.first(),
        booking.hours.last(),
    ) else {
        return DoorAnswer::NotApproved;
    };
    if day_of(now) != day_of(starts_at) {
        return DoorAnswer::WrongDay { starts_at };
    }
    if let Some((at, by)) = booking.checked_in {
        let by = by.to_owned();
        return DoorAnswer::AlreadyIn { at, by };
    }
    let ends_at = last + HOUR;
    if now >= ends_at {
        return DoorAnswer::Ended { ends_at };
    }
    if let Some(kind) = booking.card_to_see {
        return DoorAnswer::Card { kind };
    }
    DoorAnswer::In {
        court: booking.court.to_owned(),
        hours: words::hours(booking.hours),
        name: booking.name.to_owned(),
    }
}

impl DoorAnswer {
    /// `answer` in the contract with the pages.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::In { .. } => "in",
            Self::Card { .. } => "card",
            Self::AlreadyIn { .. } => "already_in",
            Self::WrongDay { .. } => "wrong_day",
            Self::Ended { .. } => "ended",
            Self::Replaced => "replaced",
            Self::NotApproved => "not_approved",
            Self::NotFound => "not_found",
        }
    }

    /// The exact words on the screen.
    pub fn sentence(&self) -> String {
        match self {
            Self::In { court, hours, name } => format!("{court}, {hours}, {name}, paid"),
            Self::Card { kind } => format!("Look at the card first: {}", kind.label()),
            Self::AlreadyIn { at, by } => {
                format!("Already checked in at {} by {by}", words::time(*at))
            }
            Self::WrongDay { starts_at } => format!("This is for {}", words::day_hour(*starts_at)),
            Self::Ended { ends_at } => format!("This booking ended at {}", words::end(*ends_at)),
            Self::Replaced => "This code was replaced".to_owned(),
            Self::NotApproved => "Not approved".to_owned(),
            Self::NotFound => "Not found".to_owned(),
        }
    }
}
