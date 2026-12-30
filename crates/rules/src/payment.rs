//! Payments to check, refunds and closing totals.

use jiff::{SignedDuration, Timestamp};
use serde::Serialize;

use crate::day::HOUR;
use crate::{Money, word_enum};

word_enum! {
    PaymentMethod {
        Cash = "cash",
        Gcash = "gcash",
        Maya = "maya",
        Bank = "bank",
    }
}

impl PaymentMethod {
    /// On screens, papers and in emails.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cash => "Cash",
            Self::Gcash => "GCash",
            Self::Maya => "Maya",
            Self::Bank => "Bank transfer",
        }
    }
}

word_enum! {
    /// Why a payment was rejected (FR-19).
    RejectReason {
        NoMoney = "no_money",
        WrongAmount = "wrong_amount",
        NumberNotFound = "number_not_found",
        UsedBefore = "used_before",
        /// Needs a note.
        Other = "other",
    }
}

impl RejectReason {
    /// What the player reads, in the email and on the page.
    pub fn sentence(self, note: Option<&str>) -> &str {
        match self {
            Self::NoMoney => "The money did not arrive",
            Self::WrongAmount => "A wrong amount arrived",
            Self::NumberNotFound => "We could not find the reference number",
            Self::UsedBefore => "This proof was used before",
            Self::Other => note.unwrap_or("We could not check the payment"),
        }
    }
}

/// Waited more than 10 minutes, or 60 minutes or less until play (GV-23).
pub fn is_urgent(proof_at: Timestamp, starts_at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(proof_at) > SignedDuration::from_mins(10)
        || starts_at.duration_since(now) <= HOUR
}

/// Why a payment cannot be approved. The text is for the clerk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ApprovalProblem {
    #[error(
        "Less than the amount due arrived. Reject it, and the money goes on the To settle list"
    )]
    TooLittle,
    #[error("This proof was used before. Write why you approve it")]
    ReasonNeeded,
}

/// Whether a payment can be approved, and the extra that then goes on the "To settle" list
/// (GV-31 to GV-35). `reason` is one that [`crate::input::reason`] has accepted.
pub fn check_approval(
    due: Money,
    arrived: Money,
    used_before: bool,
    reason: Option<&str>,
) -> Result<Money, ApprovalProblem> {
    if arrived < due {
        Err(ApprovalProblem::TooLittle)
    } else if used_before && reason.is_none() {
        Err(ApprovalProblem::ReasonNeeded)
    } else {
        Ok(arrived - due)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RefundProblem {
    #[error("Type the amount you sent back")]
    Nothing,
    #[error("A refund cannot be more than what was paid")]
    TooMuch,
}

/// All refunds together are never more than what was paid (GV-44).
pub fn check_refund(paid: Money, refunded: Money, refund: Money) -> Result<(), RefundProblem> {
    if refund <= Money::ZERO {
        Err(RefundProblem::Nothing)
    } else if refunded + refund > paid {
        Err(RefundProblem::TooMuch)
    } else {
        Ok(())
    }
}

/// Emailed invoices begin at the moment the owner confirms both numbers (GV-42).
/// Before that an approval makes a payment receipt.
pub fn makes_invoice(both_numbers_confirmed_at: Option<Timestamp>, approved_at: Timestamp) -> bool {
    both_numbers_confirmed_at.is_some_and(|confirmed_at| approved_at >= confirmed_at)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MethodTotal {
    pub method: PaymentMethod,
    pub came_in: Money,
    pub went_out: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClosingTotals {
    /// One line for each method, also for those without money.
    pub methods: Vec<MethodTotal>,
    pub came_in: Money,
    pub went_out: Money,
    pub net: Money,
}

/// Adds up one day (GV-54). Takes single payments or sums per method, in any order.
pub fn closing_totals(rows: &[MethodTotal]) -> ClosingTotals {
    let sum_of = |method: PaymentMethod| {
        let nothing = MethodTotal {
            method,
            came_in: Money::new(0, 2),
            went_out: Money::new(0, 2),
        };
        let its_rows = rows.iter().filter(|row| row.method == method);
        its_rows.fold(nothing, |sum, row| MethodTotal {
            method,
            came_in: sum.came_in + row.came_in,
            went_out: sum.went_out + row.went_out,
        })
    };
    let methods: Vec<_> = PaymentMethod::ALL.iter().copied().map(sum_of).collect();
    let came_in: Money = methods.iter().map(|total| total.came_in).sum();
    let went_out: Money = methods.iter().map(|total| total.went_out).sum();
    ClosingTotals {
        methods,
        came_in,
        went_out,
        net: came_in - went_out,
    }
}
