//! Work that happens by itself. Each job may run at any time and any number of times: it looks in the database for
//! what is due, so a restart or a second copy of the app during an update does no harm.

use std::pin::Pin;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::{App, Problem};

type Done = Pin<Box<dyn Future<Output = Result<(), Problem>> + Send>>;
type Run = fn(App) -> Done;
/// Its name, the pause between two rounds, and the work.
type Job = (&'static str, Duration, Run);

macro_rules! job {
    ($seconds:literal, $f:path) => {
        (
            stringify!($f),
            Duration::from_secs($seconds),
            (|app: App| -> Done { Box::pin(async move { $f(&app).await }) }) as Run,
        )
    };
}

fn jobs() -> Vec<Job> {
    vec![
        job!(60, crate::bookings::sweep),
        job!(2, crate::sales::make_files),
        job!(60, crate::people::settings::clean_up),
        job!(60, crate::people::access::forget_addresses),
        job!(1, crate::mail::send_due),
        job!(5, crate::mail::waited_long),
        job!(5, crate::mail::todays_bookings),
        job!(60, crate::copies::make),
        job!(120, crate::observe::watcher::emails),
        job!(60, crate::observe::compare_clocks),
    ]
}

/// Starts all jobs. They finish what they are doing when `stop` turns true.
pub fn start(app: &App, stop: &watch::Receiver<bool>) -> JoinSet<()> {
    let mut set = JoinSet::new();
    for job in jobs() {
        set.spawn(repeat(app.clone(), stop.clone(), job));
    }
    set
}

async fn repeat(app: App, mut stop: watch::Receiver<bool>, (name, pause, run): Job) {
    while !*stop.borrow() {
        // A job that fails has logged why; it simply runs again.
        if run(app.clone()).await.is_err() {
            tracing::warn!(job = name, "job failed, trying again");
        }
        tokio::select! {
            _ = tokio::time::sleep(pause) => {}
            _ = stop.changed() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use sqlx::PgPool;

    use super::*;
    use crate::testkit::Kit;

    static ROUNDS: AtomicU32 = AtomicU32::new(0);

    async fn breaks_once(_: &App) -> Result<(), Problem> {
        let round = ROUNDS.fetch_add(1, Ordering::SeqCst);
        assert!(round > 0, "the first round breaks");
        Ok(())
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn after_a_panic_the_next_round_comes_as_usual(db: PgPool) {
        let kit = Kit::empty(db).await;
        let (stop, stopped) = watch::channel(false);
        let job = tokio::spawn(repeat(kit.app.clone(), stopped, job!(0, breaks_once)));
        let second = async {
            while ROUNDS.load(Ordering::SeqCst) < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let came = tokio::time::timeout(Duration::from_secs(5), second).await;
        stop.send_replace(true);
        assert!(came.is_ok(), "there was no second round");
        job.await.expect("the job ends only when it is stopped");
    }
}
