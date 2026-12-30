//! How long things are kept (GV-57).

use jiff::civil::Date;
use jiff::{Span, ToSpan};

/// The rows of "How long things are kept", each with the day its time counts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// Invoices, credit memos, payments, discount list. From the day of the sale.
    TaxRecord,
    /// From the day of the entry.
    ActivityLog,
    /// The name on a rejected payment. From the day of the rejection.
    RejectedName,
    /// Reference numbers and fingerprints of screenshots. From the day of the proof.
    ProofMark,
    /// Screenshot, email, mobile number, private link. From the day of play, or of the rejection.
    PrivateDetails,
    /// From the day it ran out.
    UnpaidHold,
    /// Email and password of staff. From the day the account was switched off.
    StaffAccount,
    ErrorLog,
    /// The copy outside Railway.
    HourlyCopy,
    NightlyCopy,
    TaxArchive,
}

impl Kept {
    /// Everything the table keeps for 10 years stays to the end of the tenth year, so that a log
    /// entry or a reference number never goes before the invoice it belongs to.
    fn to_end_of_year(self) -> bool {
        matches!(
            self,
            Self::TaxRecord | Self::ActivityLog | Self::ProofMark | Self::TaxArchive
        )
    }

    fn time(self) -> Span {
        match self {
            Self::TaxRecord | Self::ActivityLog | Self::ProofMark | Self::TaxArchive => 10.years(),
            Self::RejectedName | Self::PrivateDetails | Self::StaffAccount => 6.months(),
            Self::UnpaidHold | Self::ErrorLog => 30.days(),
            Self::HourlyCopy => 2.days(),
            Self::NightlyCopy => 14.days(),
        }
    }
}

/// The last day of keeping. The clean-up at 3 AM on the day after deletes it.
pub fn keep_until(what: Kept, from: Date) -> Date {
    let end = from.saturating_add(what.time());
    if what.to_end_of_year() {
        end.last_of_year()
    } else {
        end
    }
}

/// The same rule for a query: the clean-up of `today` deletes every row whose day is before this.
pub fn kept_since(what: Kept, today: Date) -> Date {
    let start = today.saturating_sub(what.time());
    let start = if what.to_end_of_year() {
        start.first_of_year()
    } else {
        start
    };
    // Six months before 31 August is 28 February, which was only kept to 28 August. So look on.
    start
        .series(1.day())
        .find(|day| keep_until(what, *day) >= today)
        .unwrap_or(today)
}
