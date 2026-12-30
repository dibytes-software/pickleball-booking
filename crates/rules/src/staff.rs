//! Signing in (GV-51, GV-52).

use jiff::{SignedDuration, Timestamp};

use crate::day::HOUR;
use crate::day_of;

pub const WRONG_PASSWORDS: i16 = 5;
pub const LOCKED_FOR: SignedDuration = SignedDuration::from_mins(15);
pub const PASSWORD_DAYS: i64 = 30;
pub const SESSION_LASTS: SignedDuration = SignedDuration::from_hours(12);
pub const SESSION_IDLE: SignedDuration = HOUR;
/// Links for staff work once. A link is over at exactly this age.
pub const RESET_LINK_LASTS: SignedDuration = HOUR;
pub const INVITATION_LASTS: SignedDuration = SignedDuration::from_hours(3 * 24);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    /// The password may be checked. A right one clears the count and the lock.
    Open,
    /// Refused without looking at the password, also when it is the right one.
    Locked { until: Timestamp },
}

pub fn login_state(locked_until: Option<Timestamp>, now: Timestamp) -> LoginState {
    match locked_until {
        Some(until) if now < until => LoginState::Locked { until },
        _ => LoginState::Open,
    }
}

/// What to store after a wrong password: the new count, and until when the account is locked.
/// The fifth one locks, and after the lock the count starts again.
pub fn after_wrong_password(wrong_before: i16, now: Timestamp) -> (i16, Option<Timestamp>) {
    if wrong_before + 1 >= WRONG_PASSWORDS {
        (0, Some(now + LOCKED_FOR))
    } else {
        (wrong_before + 1, None)
    }
}

/// On day 30 after it was set, a new password is asked for.
pub fn password_due(set_at: Timestamp, now: Timestamp) -> bool {
    day_of(now).duration_since(day_of(set_at)).as_hours() >= PASSWORD_DAYS * 24
}

/// 12 hours after signing in, or 1 hour after the last click.
pub fn session_over(signed_in_at: Timestamp, last_used_at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(signed_in_at) >= SESSION_LASTS
        || now.duration_since(last_used_at) >= SESSION_IDLE
}
