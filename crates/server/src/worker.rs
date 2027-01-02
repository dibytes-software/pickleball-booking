//! Work that happens by itself. Each job may run at any time and any number of times: it looks in the database for
//! what is due, so a restart or a second copy of the app during an update does no harm.

use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::time::Duration;

use futures_util::FutureExt;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tracing::Instrument;

use crate::observe::logs;
use crate::{App, Problem};

type Done = Pin<Box<dyn Future<Output = Result<(), Problem>> + Send>>;
type Run = fn(App) -> Done;
/// Its name, the pause between two rounds, and the work.
type Job = (&'static str, Duration, Run);

/// No round needs this long. A question to the database has no limit of its own, so a lost connection or a lock that
/// nobody lets go would stop a job for good. The clean-up counts on it: a run that is older has died.
const LONGEST_ROUND: Duration = Duration::from_secs(600);

/// So long a round waits for the one before it. Where little happens a round takes milliseconds, so the jobs of a quiet
/// venue never overlap and need one connection between them. A round that takes longer, such as a copy, holds up nobody
/// for good. Much less than this, and they would overlap just when the database is slow, which makes it slower.
const MOMENT: Duration = Duration::from_secs(2);

macro_rules! job {
    ($seconds:literal, $f:path) => {
        (
            stringify!($f),
            Duration::from_secs($seconds),
            (|app: App| -> Done { Box::pin(async move { $f(&app).await }) }) as Run,
        )
    };
}

/// What each venue needs for itself.
fn jobs() -> Vec<Job> {
    vec![
        job!(60, crate::bookings::sweep),
        job!(2, crate::sales::make_files),
        job!(60, crate::people::settings::clean_up),
        job!(60, crate::people::access::forget_addresses),
        job!(60, crate::public::forget_connections),
        job!(1, crate::mail::send_due),
        job!(5, crate::mail::waited_long),
        job!(5, crate::mail::todays_bookings),
        job!(60, crate::copies::make),
    ]
}

/// What is done once for all venues. The first one does it.
fn jobs_for_all() -> Vec<Job> {
    vec![
        job!(120, crate::observe::watcher::emails),
        job!(120, crate::copies::late),
        job!(60, crate::observe::compare_clocks),
    ]
}

/// Starts all jobs. They finish what they are doing when `stop` turns true. Each venue has its own, so that one whose
/// database hangs does not hold up the others.
pub fn start(apps: &[App], stop: &watch::Receiver<bool>) -> JoinSet<()> {
    let mut set = JoinSet::new();
    for (n, app) in apps.iter().enumerate() {
        let for_all = jobs_for_all().into_iter().filter(|_| n == 0);
        for job in jobs().into_iter().chain(for_all) {
            let span = tracing::info_span!("job", venue = logs::other(&app.name));
            let job = repeat(app.clone(), stop.clone(), job);
            set.spawn(job.instrument(span));
        }
    }
    set
}

async fn repeat(app: App, mut stop: watch::Receiver<bool>, (name, pause, run): Job) {
    while !*stop.borrow() {
        let turn = tokio::time::timeout(MOMENT, app.turns.acquire()).await;
        round(name, run(app.clone()), LONGEST_ROUND).await;
        drop(turn);
        tokio::select! {
            _ = tokio::time::sleep(pause) => {}
            _ = stop.changed() => {}
        }
    }
}

/// One round. An error, a panic and a round without an end all count the same: the next one comes as usual. An error
/// and a panic have logged what happened.
async fn round(name: &str, work: Done, longest: Duration) {
    let work = AssertUnwindSafe(work).catch_unwind();
    let why = match tokio::time::timeout(longest, work).await {
        Ok(Ok(Ok(()))) => return,
        Ok(Ok(Err(_))) => "error",
        Ok(Err(_)) => "panic",
        Err(_) => "took too long",
    };
    tracing::warn!(job = name, why, "job failed, trying again");
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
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
        // Somebody else has the turn and never gives it back.
        let app = App {
            turns: Arc::new(tokio::sync::Semaphore::new(0)),
            ..kit.app.clone()
        };
        let job = repeat(app, stopped, job!(0, breaks_once));
        let job = tokio::spawn(job);
        let second = async {
            while ROUNDS.load(Ordering::SeqCst) < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let came = tokio::time::timeout(Duration::from_secs(30), second).await;
        stop.send_replace(true);
        assert!(came.is_ok(), "there was no second round");
        job.await.expect("the job ends only when it is stopped");
    }

    #[tokio::test]
    async fn a_round_without_an_end_is_given_up() {
        let hangs = Box::pin(std::future::pending());
        let round = round("hangs", hangs, Duration::from_millis(10));
        let ended = tokio::time::timeout(Duration::from_secs(5), round).await;
        assert!(ended.is_ok(), "the round still hangs");
    }
}
