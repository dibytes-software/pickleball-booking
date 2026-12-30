//! The GCash, Maya and bank accounts that players pay to (FR-46). Whoever could change them could steal every payment,
//! so each change asks for a code, tells every owner and keeps the old and the new value in the log.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use rules::{PaymentMethod, input};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::pictures::must_exist;
use super::{Account, Answer, Change, Words, in_words};
use crate::auth::Me;
use crate::error::{At, Sent, check};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem};

/// `AccountRequest` in web/src/lib/api.ts.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct AccountForm {
    method: String,
    bank_name: Option<String>,
    account_name: String,
    account_number: String,
    qr_picture_id: Option<Uuid>,
    active: bool,
}

impl From<Account> for AccountForm {
    fn from(a: Account) -> Self {
        Self {
            method: a.method,
            bank_name: a.bank_name,
            account_name: a.account_name,
            account_number: a.account_number,
            qr_picture_id: a.qr_picture_id,
            active: a.active,
        }
    }
}

impl AccountForm {
    fn checked(&self) -> Result<Self, Problem> {
        const BANK: &str = "Type the name of the bank, 2 to 80 characters";
        const NUMBER: &str = "Type the account number, 4 to 40 letters, digits, spaces and dashes";
        let mut wrong = BTreeMap::new();
        let method: Option<PaymentMethod> = self.method.parse().ok();
        let method = method.filter(|m| *m != PaymentMethod::Cash);
        let method = check(
            &mut wrong,
            "method",
            method.ok_or("Choose GCash, Maya or bank"),
        );
        let bank_name = if method == Some(PaymentMethod::Bank) {
            let typed = self.bank_name.as_deref().unwrap_or_default();
            check(&mut wrong, "bank_name", input::text(typed, 2..=80, BANK))
        } else {
            None
        };
        let account_name = check(&mut wrong, "account_name", input::name(&self.account_name));
        let number = input::text(&self.account_number, 4..=40, NUMBER);
        let allowed = |sign: char| sign.is_ascii_alphanumeric() || " +-".contains(sign);
        let number = number.ok().filter(|n| n.chars().all(allowed));
        let number = check(&mut wrong, "account_number", number.ok_or(NUMBER));
        match (method, account_name, number) {
            (Some(method), Some(account_name), Some(account_number)) if wrong.is_empty() => {
                Ok(Self {
                    method: method.to_string(),
                    bank_name,
                    account_name,
                    account_number,
                    qr_picture_id: self.qr_picture_id,
                    active: self.active,
                })
            }
            _ => Err(Problem::fields(wrong)),
        }
    }

    /// "GCash, Test Courts Inc., 0917 000 0001"
    fn sentence(&self) -> String {
        let place = match self.method.as_str() {
            "gcash" => "GCash",
            "maya" => "Maya",
            _ => self.bank_name.as_deref().unwrap_or("Bank"),
        };
        let off = if self.active { "" } else { ", switched off" };
        format!(
            "{place}, {}, {}{off}",
            self.account_name, self.account_number
        )
    }
}

pub async fn add(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<AccountForm>,
) -> Answer {
    let new = form.checked()?;
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    must_exist(&mut change.tx, "qr_picture_id", new.qr_picture_id).await?;
    sqlx::query!(
        "insert into payment_account (method, bank_name, account_name, account_number, qr_picture_id, active)
         values ($1, $2, $3, $4, $5, $6)",
        new.method,
        new.bank_name,
        new.account_name,
        new.account_number,
        new.qr_picture_id,
        new.active
    )
    .execute(&mut *change.tx)
    .await?;
    let what = format!("{} added this account: {}.", me.name, new.sentence());
    tell_owners(&mut change, &what).await?;
    change
        .finish("account.added", Words::new(), in_words(&new))
        .await
}

pub async fn put(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<i32>,
    once: Once,
    Sent(form): Sent<AccountForm>,
) -> Answer {
    let new = form.checked()?;
    let (mut change, done) = Change::begin(&app, &me, once, &form).await?;
    if let Some(answer) = done {
        return Ok(Json(answer));
    }
    let old = super::accounts(&mut change.tx).await?;
    let old = old.into_iter().find(|account| account.id == id);
    let old = AccountForm::from(old.ok_or_else(Problem::not_found)?);
    must_exist(&mut change.tx, "qr_picture_id", new.qr_picture_id).await?;
    sqlx::query!(
        "update payment_account set method = $2, bank_name = $3, account_name = $4, account_number = $5,
           qr_picture_id = $6, active = $7
         where id = $1",
        id,
        new.method,
        new.bank_name,
        new.account_name,
        new.account_number,
        new.qr_picture_id,
        new.active
    )
    .execute(&mut *change.tx)
    .await?;
    if new != old {
        let qr = if new.qr_picture_id == old.qr_picture_id {
            ""
        } else {
            " The QR picture is another one."
        };
        let (before, now) = (old.sentence(), new.sentence());
        let what = format!(
            "{} changed an account. Before: {before}. Now: {now}.{qr}",
            me.name
        );
        tell_owners(&mut change, &what).await?;
    }
    change.which = Some(("account", old.sentence()));
    change
        .finish("account.changed", in_words(&old), in_words(&new))
        .await
}

/// Every owner who is active, also the one who made the change: it may not have been this person.
async fn tell_owners(change: &mut Change<'_>, what: &str) -> Result<(), Problem> {
    let owners = sqlx::query!(
        r#"select id, email as "email!" from staff
           where role = 'owner' and switched_off_at is null and email is not null order by id"#
    )
    .fetch_all(&mut *change.tx)
    .await?;
    for owner in owners {
        let letter = Letter {
            kind: "account_changed",
            to: &owner.email,
            staff: Some(owner.id),
            data: json!({ "what": what }),
            ..Default::default()
        };
        mail::queue(&mut change.tx, change.now, letter).await?;
    }
    Ok(())
}
