//! Work that happens by itself. Each job may run at any time and any number of times: it looks in the database for
//! what is due, so a restart or a second copy of the app during an update does no harm.

use std::pin::Pin;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::{App, Problem};

type Done = Pin<Box<dyn Future<Output = Result<(), Problem>> + Send>>;
type Run = fn(App) -> Done;

macro_rules! job {
    ($seconds:literal, $f:path) => {
        (
            stringify!($f),
            Duration::from_secs($seconds),
            (|app: App| -> Done { Box::pin(async move { $f(&app).await }) }) as Run,
        )
    };
}

fn jobs() -> Vec<(&'static str, Duration, Run)> {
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
    for (name, pause, run) in jobs() {
        let (app, mut stop) = (app.clone(), stop.clone());
        set.spawn(async move {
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
        });
    }
    set
}
