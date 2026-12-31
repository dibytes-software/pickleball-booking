//! Prices, VAT and legal discounts.

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff::civil::{Date, Weekday};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

use crate::day::local;
use crate::{day_of, word_enum};

/// Pesos, always with two places, so that JSON says `"400.00"`.
pub type Money = Decimal;

/// Half a centavo goes up. Also for a zero from the database, which arrives without places.
pub fn two_places(amount: Decimal) -> Money {
    let mut money = amount.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    money.rescale(2);
    money
}

fn percent(of_hundred: i64) -> Decimal {
    Decimal::new(of_hundred, 2)
}

word_enum! {
    /// One booking has at most one of these.
    DiscountKind {
        Senior = "senior",
        Pwd = "pwd",
        /// National athletes and their coaches.
        Athlete = "athlete",
        /// Medal of Valor awardees.
        Valor = "valor",
    }
}

impl DiscountKind {
    /// Senior citizens and PWDs pay no VAT, the others do.
    pub fn vat_free(self) -> bool {
        matches!(self, Self::Senior | Self::Pwd)
    }

    /// The kind of card, on screens and invoices.
    pub fn label(self) -> &'static str {
        match self {
            Self::Senior => "Senior citizen",
            Self::Pwd => "PWD",
            Self::Athlete => "National athlete or coach",
            Self::Valor => "Medal of Valor",
        }
    }
}

/// The amounts of one booking or document. `total = before_vat - discount + vat`, and also
/// `total = vatable_sales + vat_exempt_sales + vat`: both sales figures are after the discount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amounts {
    /// The prices of the hours added up, before any discount, VAT included.
    pub listed: Money,
    pub before_vat: Money,
    pub discount: Money,
    pub vat: Money,
    /// What the player pays.
    pub total: Money,
    pub vatable_sales: Money,
    pub vat_exempt_sales: Money,
}

/// Each amount is rounded once, on the whole booking, never hour by hour (GV-5).
pub fn amounts(listed: Money, kind: Option<DiscountKind>) -> Amounts {
    let zero = Decimal::new(0, 2);
    let listed = two_places(listed);
    let before_vat = two_places(listed / percent(112));
    let discount = match kind {
        None => zero,
        Some(_) => two_places(before_vat * percent(20)),
    };
    let left = before_vat - discount;
    let vat_free = kind.is_some_and(DiscountKind::vat_free);
    let vat = match kind {
        None => listed - before_vat,
        Some(_) if vat_free => zero,
        Some(_) => two_places(left * percent(12)),
    };
    Amounts {
        listed,
        before_vat,
        discount,
        vat,
        total: left + vat,
        vatable_sales: if vat_free { zero } else { left },
        vat_exempt_sales: if vat_free { left } else { zero },
    }
}

/// What goes back when only hours with a list price of `kept_listed` are left: what was paid minus
/// what the kept hours cost under the same rule (GV-12). With nothing kept it is all of it (GV-44).
pub fn part_lost(paid: &Amounts, kept_listed: Money, kind: Option<DiscountKind>) -> Amounts {
    let kept = amounts(kept_listed, kind);
    Amounts {
        listed: paid.listed - kept.listed,
        before_vat: paid.before_vat - kept.before_vat,
        discount: paid.discount - kept.discount,
        vat: paid.vat - kept.vat,
        total: paid.total - kept.total,
        vatable_sales: paid.vatable_sales - kept.vatable_sales,
        vat_exempt_sales: paid.vat_exempt_sales - kept.vat_exempt_sales,
    }
}

/// The amounts behind a refund that is no whole number of hours: the same share of each amount, and
/// a total of exactly `back`. `sale` is what the invoice still stands for.
pub fn share_of(sale: &Amounts, back: Money) -> Amounts {
    if sale.total.is_zero() || back == sale.total {
        return *sale;
    }
    let share = |amount: Money| two_places(amount * back / sale.total);
    let discount = share(sale.discount);
    let vat_free = sale.vat.is_zero();
    let before_vat = if vat_free {
        back + discount
    } else {
        share(sale.before_vat)
    };
    let left = before_vat - discount;
    let zero = Decimal::new(0, 2);
    Amounts {
        listed: share(sale.listed),
        before_vat,
        discount,
        vat: back - left,
        total: back,
        vatable_sales: if vat_free { zero } else { left },
        vat_exempt_sales: if vat_free { left } else { zero },
    }
}

/// What a player with a legal discount still pays when the card is missing at the door (GV-11).
pub fn to_pay_without_card(paid: &Amounts) -> Money {
    amounts(paid.listed, None).total - paid.total
}

/// The new invoice after that: over the money that is really there. `kept` is what is left of `paid` after goodwill,
/// which the player keeps.
pub fn invoice_without_card(paid: &Amounts, kept: Money) -> Amounts {
    amounts(kept + to_pay_without_card(paid), None)
}

/// The price of each hour of the day, 0 to 23. Every court costs the same.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PriceList {
    pub weekday: [Option<Money>; 24],
    pub weekend: [Option<Money>; 24],
    /// Dates the owner marked: they use the weekend price.
    pub marked: BTreeSet<Date>,
}

impl PriceList {
    pub fn has_weekend_price(&self, day: Date) -> bool {
        matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) || self.marked.contains(&day)
    }

    /// The price of the hour that begins at this moment. `None` when the owner has set none.
    pub fn price(&self, starts_at: Timestamp) -> Option<Money> {
        let prices = if self.has_weekend_price(day_of(starts_at)) {
            &self.weekend
        } else {
            &self.weekday
        };
        prices[local(starts_at).hour() as usize]
    }

    /// The listed total of a selection. `None` when one of the hours has no price.
    pub fn total(&self, hours: &[Timestamp]) -> Option<Money> {
        let prices = hours.iter().map(|hour| self.price(*hour));
        prices.sum::<Option<Money>>().map(two_places)
    }
}
