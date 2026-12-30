//! Signing in (GV-51, GV-52).

use jiff::{SignedDuration, Timestamp};

use crate::day::HOUR;
use crate::day_of;

pub const WRONG_PASSWORDS: i32 = 5;
pub const LOCKED_FOR: SignedDuration = SignedDuration::from_mins(15);
pub const PASSWORD_DAYS: i64 = 30;
pub const SESSION_LASTS: SignedDuration = SignedDuration::from_hours(12);
pub const SESSION_IDLE: SignedDuration = HOUR;
/// Links for staff work once. A link is over at exactly this age.
pub const RESET_LINK_LASTS: SignedDuration = HOUR;
pub const INVITATION_LASTS: SignedDuration = SignedDuration::from_hours(3 * 24);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    /// The password may be checked. A right one sets the count to 0, a wrong one to this plus 1.
    /// The count starts again after a lock.
    Open { wrong_before: i32 },
    /// Refused without looking at the password.
    Locked { until: Timestamp },
}

/// `wrong` is the number of wrong passwords in a row, `last_wrong_at` the moment of the last one.
pub fn login_state(wrong: i32, last_wrong_at: Option<Timestamp>, now: Timestamp) -> LoginState {
    if wrong < WRONG_PASSWORDS {
        return LoginState::Open {
            wrong_before: wrong,
        };
    }
    match last_wrong_at.map(|last| last + LOCKED_FOR) {
        Some(until) if now < until => LoginState::Locked { until },
        _ => LoginState::Open { wrong_before: 0 },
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
