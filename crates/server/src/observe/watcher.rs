//! Signals to the service outside Railway that tells the owner about trouble (NFR-24). It knows when a signal is due and
//! writes to the owner itself when one is missing or bad, so trouble is reported even when this app and its emails are
//! down. Any service works that takes a call to `<address>` as "all right" and one to `<address>/fail` as "trouble".

use std::time::Duration;

use jiff::SignedDuration;
use jiff_sqlx::ToSqlx;

use crate::{App, Problem};

/// Longer than this and an email counts as stuck.
const EMAIL_MAY_WAIT: SignedDuration = SignedDuration::from_mins(30);

/// One signal. If it cannot be delivered the watcher misses it, which is what it is there for.
pub async fn tell(app: &App, address: &str, all_right: bool) {
    let address = format!("{address}{}", if all_right { "" } else { "/fail" });
    for pause in [1, 5, 0] {
        let sent = app.http.post(&address).send().await;
        if sent.is_ok_and(|answer| answer.status().is_success()) {
            return;
        }
        tokio::time::sleep(Duration::from_secs(pause)).await;
    }
    tracing::warn!("the watcher did not take a signal");
}

/// Every two minutes: is an email stuck?
pub async fn emails(app: &App) -> Result<(), Problem> {
    let stuck = sqlx::query_scalar!(
        r#"select exists (select from email where state = 'waiting' and created_at < $1) as "stuck!""#,
        (app.clock.now() - EMAIL_MAY_WAIT).to_sqlx()
    )
    .fetch_one(&app.db)
    .await?;
    tell(app, &app.settings.watch_emails_url, !stuck).await;
    Ok(())
}
