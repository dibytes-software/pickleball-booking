//! A wrong name on an invoice: a credit memo cancels it, and a new invoice carries the right one (GV-45).

use std::collections::BTreeMap;

use axum::extract::State;
use axum::{Extension, Json};
use rules::input;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::issue::{credit_memo, sale, valid_invoice};
use crate::activity::{By, Entry};
use crate::auth::Me;
use crate::bookings::Company;
use crate::desk::counter::Change;
use crate::error::{At, Sent, check};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem};

#[derive(Deserialize, Serialize)]
pub(super) struct Correction {
    name: String,
    company: Option<Company>,
    reason: String,
}

impl Correction {
    fn checked(&self) -> Result<Self, Problem> {
        let mut wrong = BTreeMap::new();
        let name = check(&mut wrong, "name", input::name(&self.name));
        let company = self.company.as_ref().map(|c| c.checked(&mut wrong));
        let reason = check(&mut wrong, "reason", input::reason(&self.reason));
        match (name, reason) {
            (Some(name), Some(reason)) if wrong.is_empty() => Ok(Self {
                name,
                company,
                reason,
            }),
            _ => Err(Problem::fields(wrong)),
        }
    }
}

/// POST /api/staff/bookings/{code}/correct-invoice
pub(super) async fn invoice(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(code): At<String>,
    once: Once,
    Sent(sent): Sent<Correction>,
) -> Result<Json<Value>, Problem> {
    let to = sent.checked()?;
    let mut change = match Change::begin(&app, once, &code, &sent).await? {
        Ok(change) => change,
        Err(answer) => return Ok(answer),
    };
    let (db, now, booking) = (&mut *change.tx, change.now, change.line.id);
    if change.line.state != "confirmed" {
        let message = "Only the invoice of a confirmed booking can be corrected.";
        return Err(Problem::conflict("not_possible", message));
    }
    let Some(old) = valid_invoice(db, booking).await? else {
        let message = "This booking has no emailed invoice to correct.";
        return Err(Problem::conflict("not_possible", message));
    };
    if to.company.is_some() && old.paper.discount.is_some() {
        let both = input::COMPANY_OR_DISCOUNT.to_owned();
        return Err(Problem::fields([("company", both)].into()));
    }
    let memo = credit_memo(db, now, booking, &old.left, &to.reason).await?;
    let company = to.company.as_ref();
    let email = sqlx::query_scalar!(
        "update booking set name = $2, company_name = $3, company_address = $4, company_tin = $5
         where id = $1 returning email",
        booking,
        to.name,
        company.map(|c| c.name.as_str()),
        company.map(|c| c.address.as_str()),
        company.map(|c| c.tin.as_str()),
    )
    .fetch_one(&mut *db)
    .await?;
    let new = sale(db, now, booking, old.left).await?;
    if let Some(to) = &email {
        let letter = Letter {
            kind: "yours",
            to,
            booking: Some(booking),
            document: Some(new.id),
            ..Default::default()
        };
        mail::queue(db, now, letter).await?;
    }
    let buyer = &old.paper.buyer;
    let entry = Entry {
        by: By::Staff(&me),
        action: "invoice.corrected",
        booking: Some(booking),
        old: Some(json!({"invoice": old.number, "name": buyer.name, "company": buyer.company})),
        new: Some(json!({
            "invoice": new.number, "credit_memo": memo.and_then(|m| m.number), "name": to.name, "company": to.company,
        })),
        reason: Some(&to.reason),
    };
    change.finish(&me, entry).await
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::sales::tests::{Sale, ana, code_of, paper};
    use crate::testkit::Kit;

    fn right_name() -> Value {
        json!({
            "name": "Ana Cruz",
            "company": {"name": "Ace Trading Corp.", "address": "88 Sample Avenue, Makati", "tin": "987-654-321-001"},
            "reason": "The company name was wrong",
        })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn gv_45_wrong_name(db: PgPool) {
        let kit = Kit::venue(db).await;
        kit.permit(41).await;
        let sale = Sale {
            company: Some(("Ase Trading", "88 Sample Avenue, Makati", "987654321001")),
            ..ana()
        };
        let (booking, first) = sale.sold(&kit).await;
        assert_eq!(first.number, Some(42));
        let before = paper(&kit, first.id).await;
        let path = format!(
            "/api/staff/bookings/{}/correct-invoice",
            code_of(&kit, booking).await
        );
        let (ben, carla) = (kit.sign_in("Ben").await, kit.sign_in("Carla").await);
        assert_eq!(kit.post(&path, &ben, right_name()).await.0, 403);

        let (status, record) = kit.post(&path, &carla, right_name()).await;
        assert_eq!(status, 200, "{record}");
        let documents = record["documents"].as_array().expect("documents");
        let short: Vec<_> = documents
            .iter()
            .map(|d| json!([d["kind"], d["number"], d["total"], d["corrects"]]))
            .collect();
        let expected = [
            json!(["invoice", 42, "400.00", null]),
            json!(["credit_memo", 1, "400.00", 42]),
            json!(["invoice", 43, "400.00", null]),
        ];
        assert_eq!(short, expected);
        let id = |i: usize| {
            let text = documents[i]["id"].as_str().expect("id");
            text.parse::<Uuid>().expect("id")
        };
        let name = |paper: papers::Paper| paper.buyer.company.expect("company").name;
        assert_eq!(name(paper(&kit, id(2)).await), "Ace Trading Corp.");
        // The credit memo cancels what was printed, and the first invoice still says what it said.
        assert_eq!(name(paper(&kit, id(1)).await), "Ase Trading");
        assert_eq!(paper(&kit, first.id).await, before);

        let entry = &record["history"][0];
        assert_eq!(
            (&entry["action"], &entry["who"]),
            (&json!("invoice.corrected"), &json!("Carla"))
        );
        assert_eq!(entry["old_value"]["invoice"], 42);
        assert_eq!(entry["new_value"]["invoice"], 43);
        assert_eq!(entry["reason"], "The company name was wrong");
        // The player gets the letter again, with the new invoice.
        let letters = "select count(*) from email e join sales_document d on d.id = e.document_id
                       where e.kind = 'yours' and d.number in (42, 43)";
        assert_eq!(kit.count(letters).await, 2);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_an_emailed_invoice_can_be_corrected(db: PgPool) {
        let kit = Kit::venue(db).await;
        let receipt = ana().of("Leo", 1).sold(&kit).await.0;
        kit.permit(41).await;
        let senior = Sale {
            discount: Some(("senior", "OSCA-12345")),
            ..ana()
        };
        let senior = senior.sold(&kit).await.0;
        let carla = kit.sign_in("Carla").await;
        for (booking, body, code) in [
            (receipt, right_name(), "not_possible"),
            (senior, right_name(), "check_fields"),
            (
                senior,
                json!({"name": "R", "company": null, "reason": "no"}),
                "check_fields",
            ),
        ] {
            let path = format!(
                "/api/staff/bookings/{}/correct-invoice",
                code_of(&kit, booking).await
            );
            let (_, answer) = kit.post(&path, &carla, body).await;
            assert_eq!(answer["code"], code, "{answer}");
        }
        assert_eq!(kit.count("select count(*) from sales_document").await, 2);
        assert_eq!(
            kit.count("select last_number::bigint from number_series where kind = 'credit_memo'")
                .await,
            0
        );
    }
}
