//! The nightly clean-up (FR-61, GV-57): what has passed its time in "How long things are kept" goes.
//!
//! Every step takes a few rows at a time in a transaction of its own, so nobody waits for it, and a step that broke
//! off simply goes on the next time.

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::{INVITATION_LASTS, Kept, at_hour, kept_since};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::privacy;
use crate::activity::{self, By, Entry};
use crate::people::access::TRIES_LAST;
use crate::{App, Problem, bookings};

const NAME: &str = "clean_up";
const ROWS_AT_ONCE: i64 = 500;
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// 3 AM.
const HOUR_OF_NIGHT: SignedDuration = SignedDuration::from_hours(3);
/// A run that has not finished by then has died: the worker gives no round longer than this.
const RUN_LASTS: SignedDuration = SignedDuration::from_mins(10);

/// Once for each day, from 3 AM on. The worker asks every minute. After a downtime the last night is made up for, and
/// that also deletes what earlier nights would have deleted.
pub async fn clean_up(app: &App) -> Result<(), Problem> {
    let now = app.clock.now();
    // Each time, not only at night: a saved answer can hold what a booking holds, so it goes after 24 hours.
    all_of(|| old_answers(app, now - DAY)).await?;
    let day = rules::day_of(now - HOUR_OF_NIGHT);
    let begun = sqlx::query!(
        "insert into job_run as j (name, period, started_at) values ($1, $2, $3)
         on conflict (name, period) do update set started_at = $3 where j.done_at is null and j.started_at <= $4",
        NAME,
        day.to_string(),
        now.to_sqlx(),
        (now - RUN_LASTS).to_sqlx(),
    )
    .execute(&app.db)
    .await?;
    if begun.rows_affected() == 0 {
        return Ok(());
    }
    let mut gone = private_data(app, day).await?;
    gone.extend(old_records(app, day).await?);
    gone.retain(|_, rows| *rows > 0);
    let leftovers = leftovers(app, now, day).await?;

    let mut tx = app.db.begin().await?;
    sqlx::query!(
        "update job_run set done_at = $3, result = $4 where name = $1 and period = $2",
        NAME,
        day.to_string(),
        now.to_sqlx(),
        json!({"gone": gone, "leftovers": leftovers}),
    )
    .execute(&mut *tx)
    .await?;
    if !gone.is_empty() {
        let entry = Entry {
            by: By::System,
            action: "clean_up.done",
            booking: None,
            old: None,
            new: Some(json!(gone)),
            reason: None,
        };
        activity::write(&mut tx, now, entry).await?;
    }
    tx.commit().await?;
    Ok(())
}

type Gone = BTreeMap<&'static str, u64>;

/// Runs a step until it finds less than a full load.
async fn all_of<F>(step: impl Fn() -> F) -> Result<u64, Problem>
where
    F: Future<Output = Result<u64, Problem>>,
{
    let mut all = 0;
    loop {
        let rows = step().await?;
        all += rows;
        if rows < ROWS_AT_ONCE as u64 {
            return Ok(all);
        }
    }
}

/// Unpaid holds, contact details, screenshots, private links, names without a sale, staff who left.
async fn private_data(app: &App, day: Date) -> Result<Gone, Problem> {
    // A hold that ran out while the app was down is still called "held".
    bookings::sweep(app).await?;
    let holds = at_hour(kept_since(Kept::UnpaidHold, day), 0);
    let private = kept_since(Kept::PrivateDetails, day);
    let rejected = at_hour(kept_since(Kept::RejectedName, day), 0);
    let staff = at_hour(kept_since(Kept::StaffAccount, day), 0);
    Ok(Gone::from([
        ("unpaid_holds", all_of(|| unpaid_holds(app, holds)).await?),
        (
            "contact_details",
            all_of(|| contact_details(app, private)).await?,
        ),
        (
            "names_on_rejected_payments",
            all_of(|| rejected_names(app, rejected)).await?,
        ),
        ("staff_accounts", staff_accounts(app, staff).await?),
        (
            "emails_to_staff",
            all_of(|| emails_to_staff(app, at_hour(private, 0))).await?,
        ),
    ]))
}

async fn unpaid_holds(app: &App, before: Timestamp) -> Result<u64, Problem> {
    let mut tx = app.db.begin().await?;
    let ids = sqlx::query_scalar!(
        "select id from booking b where state = 'ran_out' and hold_ends_at < $1
           and not exists (select from payment p where p.booking_id = b.id)
         order by id limit $2 for update skip locked",
        before.to_sqlx(),
        ROWS_AT_ONCE,
    )
    .fetch_all(&mut *tx)
    .await?;
    delete_bookings(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(ids.len() as u64)
}

/// Six months after the day of play. A rejected payment counts from the rejection.
async fn contact_details(app: &App, since: Date) -> Result<u64, Problem> {
    let mut tx = app.db.begin().await?;
    let ids = sqlx::query_scalar!(
        r#"select b.id as "id!" from booking b left join payment p on p.booking_id = b.id and p.purpose = 'booking'
           where (b.link_secret is not null or b.email is not null or b.mobile is not null
               or exists (select from screenshot s where s.payment_id = p.id))
             and case when p.decision = 'rejected' then p.decided_at < $1 else b.play_day < $2 end
           order by b.id limit $3 for update of b skip locked"#,
        at_hour(since, 0).to_sqlx(),
        since.to_sqlx(),
        ROWS_AT_ONCE,
    )
    .fetch_all(&mut *tx)
    .await?;
    privacy::clear_contact(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(ids.len() as u64)
}

async fn rejected_names(app: &App, before: Timestamp) -> Result<u64, Problem> {
    let mut tx = app.db.begin().await?;
    let ids = sqlx::query_scalar!(
        "select b.id from booking b join payment p on p.booking_id = b.id and p.purpose = 'booking'
         where p.decision = 'rejected' and p.decided_at < $1 and b.state in ('rejected', 'refunded') and b.name <> $2
           and not exists (select from sales_document d where d.booking_id = b.id)
           and not exists (select from to_settle t where t.booking_id = b.id and t.closed_at is null)
         order by b.id limit $3 for update of b skip locked",
        before.to_sqlx(),
        privacy::NO_NAME,
        ROWS_AT_ONCE,
    )
    .fetch_all(&mut *tx)
    .await?;
    privacy::clear_names(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(ids.len() as u64)
}

/// The name stays, because the log and old decisions show it.
async fn staff_accounts(app: &App, before: Timestamp) -> Result<u64, Problem> {
    let before = before.to_sqlx();
    let mut tx = app.db.begin().await?;
    let ids = sqlx::query_scalar!(
        "update staff set email = null, email_key = null, password_hash = null, password_set_at = null,
           totp_secret = null
         where switched_off_at < $1 and (email is not null or password_hash is not null or totp_secret is not null)
         returning id",
        before
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!("delete from backup_code where staff_id = any($1)", &ids)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("delete from staff_link where staff_id = any($1)", &ids)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("delete from session where staff_id = any($1)", &ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(ids.len() as u64)
}

/// An email to a player loses its address together with the booking. One to staff has no such day, so its own counts.
async fn emails_to_staff(app: &App, before: Timestamp) -> Result<u64, Problem> {
    let gone = sqlx::query!(
        "delete from email where id in (
           select id from email where (staff_id is not null or booking_id is null) and created_at < $1 limit $2 for update skip locked)",
        before.to_sqlx(),
        ROWS_AT_ONCE,
    )
    .execute(&app.db)
    .await?;
    Ok(gone.rows_affected())
}

/// Invoices, credit memos, receipts, the log, and then the bookings and payments they belonged to.
async fn old_records(app: &App, day: Date) -> Result<Gone, Problem> {
    let since = kept_since(Kept::TaxRecord, day);
    let due = sqlx::query_scalar!(
        r#"select exists (select from sales_document where issued_on < $1)
             or exists (select from activity_log where at < $2) as "due!""#,
        since.to_sqlx(),
        at_hour(since, 0).to_sqlx(),
    )
    .fetch_one(&app.db)
    .await?;
    let mut gone = Gone::new();
    if due {
        // The database does this itself. It counts the ten years of a log entry from the day it is given, so it gets
        // the first day of the year: then no entry goes before the invoice it belongs to. Each call clears a month.
        let (mut documents, mut log_entries) = (0, 0);
        loop {
            let purged = sqlx::query!(
                r#"select documents as "documents!", log_entries as "log_entries!" from purge_tax_records($1)"#,
                day.first_of_year().to_sqlx()
            )
            .fetch_one(&app.db)
            .await?;
            if purged.documents == 0 && purged.log_entries == 0 {
                break;
            }
            documents += purged.documents.unsigned_abs();
            log_entries += purged.log_entries.unsigned_abs();
        }
        gone.insert("documents", documents);
        gone.insert("log_entries", log_entries);
    }
    gone.insert(
        "bookings_and_payments",
        all_of(|| old_bookings(app, since)).await?,
    );
    Ok(gone)
}

/// Bookings with money, ten years after the year in which the last thing happened to it. An entry that is still open
/// on To settle stays.
async fn old_bookings(app: &App, since: Date) -> Result<u64, Problem> {
    let mut tx = app.db.begin().await?;
    let ids = sqlx::query_scalar!(
        "select b.id from booking b
         where b.made_at < $1 and (b.paper_date is null or b.paper_date < $2)
           and exists (select from payment p where p.booking_id = b.id)
           and not exists (select from sales_document d where d.booking_id = b.id)
           and not exists (select from payment p left join refund r on r.payment_id = p.id where p.booking_id = b.id
             and (p.sent_at >= $1 or p.decided_at >= $1 or r.refunded_on >= $2))
           and not exists (select from to_settle t where t.booking_id = b.id
             and (t.closed_at is null or t.closed_at >= $1))
         order by b.id limit $3 for update of b skip locked",
        at_hour(since, 0).to_sqlx(),
        since.to_sqlx(),
        ROWS_AT_ONCE,
    )
    .fetch_all(&mut *tx)
    .await?;
    delete_bookings(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok(ids.len() as u64)
}

/// The caller has locked them. Hours, door codes and emails of a booking go with it.
async fn delete_bookings(db: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query!(
        "delete from refund where payment_id in (select id from payment where booking_id = any($1))",
        ids
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!("delete from to_settle where booking_id = any($1)", ids)
        .execute(&mut *db)
        .await?;
    sqlx::query!("delete from payment where booking_id = any($1)", ids)
        .execute(&mut *db)
        .await?;
    sqlx::query!("delete from court_hour where booking_id = any($1)", ids)
        .execute(&mut *db)
        .await?;
    sqlx::query!("delete from booking where id = any($1)", ids)
        .execute(db)
        .await?;
    Ok(())
}

/// Rows without a time of their own in the requirements. They only served a moment that is over.
async fn leftovers(app: &App, now: Timestamp, day: Date) -> Result<u64, Problem> {
    let month_ago = at_hour(kept_since(Kept::ErrorLog, day), 0).to_sqlx();
    let half_year_ago = at_hour(kept_since(Kept::PrivateDetails, day), 0).to_sqlx();
    let links = sqlx::query!(
        "delete from staff_link where used_at is not null or ends_at <= $1",
        now.to_sqlx()
    );
    let links = links.execute(&app.db).await?.rows_affected();
    // An invitation holds its link in plain text.
    let letters = sqlx::query!(
        "update email set data = '{}' where kind = 'set_password' and state <> 'waiting' and data <> '{}'
           and created_at < $1",
        (now - INVITATION_LASTS).to_sqlx()
    );
    let letters = letters.execute(&app.db).await?.rows_affected();
    // A session is over after 12 hours at most. It stays a while to show the owner when someone was last here.
    let sessions = sqlx::query!("delete from session where last_used_at < $1", month_ago);
    let sessions = sessions.execute(&app.db).await?.rows_affected();
    // These rows let a repeated report count once. Resend repeats one for about 28 hours, and a signature is good for
    // 5 minutes (mail/reports.rs).
    let reports = sqlx::query!("delete from mail_report where at < $1", month_ago);
    let reports = reports.execute(&app.db).await?.rows_affected();
    // By then the next wrong try begins a new count anyway (people/access/strangers.rs).
    let strangers = sqlx::query!(
        "delete from unknown_sign_in where last_at < $1",
        (now - TRIES_LAST).to_sqlx()
    );
    let strangers = strangers.execute(&app.db).await?.rows_affected();
    let runs = sqlx::query!("delete from job_run where started_at < $1", half_year_ago);
    let runs = runs.execute(&app.db).await?.rows_affected();
    Ok(links + letters + sessions + reports + strangers + runs)
}

async fn old_answers(app: &App, before: Timestamp) -> Result<u64, Problem> {
    let gone = sqlx::query!(
        "delete from request where key in (select key from request where created_at < $1 limit $2)",
        before.to_sqlx(),
        ROWS_AT_ONCE,
    )
    .execute(&app.db)
    .await?;
    Ok(gone.rows_affected())
}
