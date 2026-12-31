//! After a restore (docs/RUNBOOK.md, part 5): people hold papers with numbers that this database no longer knows, and at
//! another hosting company sales go back to paper invoices until the BIR has answered. The nightly check learns which
//! ends of the activity log are gone because of the restore.

use serde_json::{Value, json};
use sqlx::PgConnection;

use super::check::other_logs;
use super::store::Store;
use crate::activity::{self, By, Entry};
use crate::{App, Problem};

/// Never this many papers are lost between two copies. More is a slip of the finger, and a number that was skipped
/// cannot be taken back.
const MOST_LOST: i32 = 1000;

#[derive(Debug, clap::Args)]
pub struct Seen {
    /// The highest invoice number that was emailed, shown on a screen or printed. 0 if there was none.
    #[arg(long, value_parser = clap::value_parser!(i32).range(0..))]
    pub last_invoice: i32,
    /// The highest credit memo number, in the same way.
    #[arg(long, value_parser = clap::value_parser!(i32).range(0..))]
    pub last_credit_memo: i32,
    /// New sales get paper invoices again, until the owner starts emailed ones as on the first day.
    #[arg(long)]
    pub back_to_paper: bool,
}

/// Goes on behind the numbers that people have seen. A number that is lower than the last one here changes nothing.
/// Gives what the owner should read.
pub async fn after_restore(app: &App, seen: &Seen) -> Result<String, Problem> {
    let mut tx = app.db.begin().await?;
    // In the same order as the page for the BIR numbers. No approval takes a number meanwhile.
    sqlx::query!("select only_one from venue for update")
        .fetch_optional(&mut *tx)
        .await?;
    sqlx::query!("select kind from number_series order by kind for update")
        .fetch_all(&mut *tx)
        .await?;
    let old = standing(&mut tx).await?;
    skip(&mut tx, "invoice", seen.last_invoice).await?;
    skip(&mut tx, "credit_memo", seen.last_credit_memo).await?;
    if seen.back_to_paper {
        sqlx::query!("update venue set invoices_since = null")
            .execute(&mut *tx)
            .await?;
    }
    let new = standing(&mut tx).await?;
    if old != new {
        let entry = Entry {
            by: By::System,
            action: "invoices.after_restore",
            booking: None,
            old: Some(old),
            new: Some(new.clone()),
            reason: None,
        };
        activity::write(&mut tx, app.clock.now(), entry).await?;
    }
    tx.commit().await?;
    let sales = match new["invoices_since"] {
        Value::Null => "New sales get a payment receipt by email and an invoice on paper.",
        _ => "New sales get an emailed invoice.",
    };
    Ok(format!(
        "Used up to: invoice {}, credit memo {}. {sales}{}",
        new["last_invoice"],
        new["last_credit_memo"],
        explain_the_log(app).await?
    ))
}

/// Copies from after the moment that was restored end with entries that are gone now. From here on the nightly check
/// does not count them. The owner sees the oldest: one from before that moment means that somebody changed the log.
async fn explain_the_log(app: &App) -> Result<String, Problem> {
    let store = Store::open(app)?;
    let others = other_logs(app, &store).await?;
    let chains: Vec<_> = others.iter().map(|(_, chain)| chain.as_str()).collect();
    store.note_taken_away(&chains).await?;
    Ok(match others.first() {
        None => String::new(),
        Some((oldest, _)) => format!(
            "\nCopies with entries of the activity log that are gone here: {}. The oldest is {oldest}.",
            others.len()
        ),
    })
}

async fn skip(db: &mut PgConnection, kind: &str, seen: i32) -> Result<(), Problem> {
    let series = sqlx::query!(
        "select last_number, range_to from number_series where kind = $1",
        kind
    )
    .fetch_one(&mut *db)
    .await?;
    let (last, end) = (series.last_number, series.range_to);
    let what = kind.replace('_', " ");
    if seen > end {
        let message = format!("The range of the BIR ends with {what} {end}. {seen} is above it.");
        return Err(Problem::refused("not_possible", message));
    }
    if seen - last > MOST_LOST {
        let message = format!(
            "The last {what} here is {last}. {seen} would skip more than {MOST_LOST} numbers, and that cannot be undone."
        );
        return Err(Problem::refused("not_possible", message));
    }
    sqlx::query!(
        "update number_series set last_number = $2 where kind = $1 and last_number < $2",
        kind,
        seen
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn standing(db: &mut PgConnection) -> Result<Value, Problem> {
    let row = sqlx::query!(
        r#"select i.last_number as last_invoice, m.last_number as last_credit_memo, v.invoices_since as "since?"
           from number_series i join number_series m on m.kind = 'credit_memo' left join venue v on true
           where i.kind = 'invoice'"#
    )
    .fetch_one(db)
    .await?;
    Ok(json!({
        "last_invoice": row.last_invoice,
        "last_credit_memo": row.last_credit_memo,
        "invoices_since": row.since.map(|at| at.to_jiff()),
    }))
}
