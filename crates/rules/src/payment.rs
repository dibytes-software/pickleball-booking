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
pub struct MoneyFlow {
    pub received: Money,
    pub refunded: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClosingTotals {
    pub cash: MoneyFlow,
    pub gcash: MoneyFlow,
    pub maya: MoneyFlow,
    pub bank: MoneyFlow,
    pub all: MoneyFlow,
    pub net: Money,
}

/// Adds up one day (GV-54). Takes single payments or sums per method, in any order.
pub fn closing_totals(flows: &[(PaymentMethod, MoneyFlow)]) -> ClosingTotals {
    let sum = |methods: &[PaymentMethod]| {
        let nothing = MoneyFlow {
            received: Money::new(0, 2),
            refunded: Money::new(0, 2),
        };
        let wanted = flows.iter().filter(|(method, _)| methods.contains(method));
        wanted.fold(nothing, |sum, (_, flow)| MoneyFlow {
            received: sum.received + flow.received,
            refunded: sum.refunded + flow.refunded,
        })
    };
    let all = sum(PaymentMethod::ALL);
    ClosingTotals {
        cash: sum(&[PaymentMethod::Cash]),
        gcash: sum(&[PaymentMethod::Gcash]),
        maya: sum(&[PaymentMethod::Maya]),
        bank: sum(&[PaymentMethod::Bank]),
        net: all.received - all.refunded,
        all,
    }
}
