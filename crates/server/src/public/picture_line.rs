//! The line in front of the work that costs the most: opening a picture that a stranger has sent.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, Weak};
use std::time::Duration;

use axum::body::Bytes;
use axum::http::StatusCode;
use pictures::{Picture, PictureError};
use tokio::sync::{Mutex, Semaphore};
use tokio::time::timeout;

use crate::Problem;
use crate::people::access::Source;

/// Pictures that are open at the same moment, those of all venues together. An ordinary one needs up to 160 MB while it
/// is open, a large one up to 480 MB (crates/pictures/tests/memory.rs), so all of them together 1.1 GB.
pub static ORDINARY: Semaphore = Semaphore::const_new(4);
/// Large ones have a place of their own. So nobody who sends them, by chance or on purpose, holds up a screenshot.
pub static LARGE: Semaphore = Semaphore::const_new(1);

/// The connections that wait or whose picture is open. Each takes one place at a time, however many it sends: ten slow
/// files from one connection hold up the others no longer than one.
static CONNECTIONS: LazyLock<std::sync::Mutex<HashMap<Source, Weak<Mutex<()>>>>> =
    LazyLock::new(Default::default);

/// How long a picture waits for its turn. A screenshot takes 0.7 seconds and the slowest file about 5, so the ten
/// proofs that one connection may send at once are over before one of them is turned away. The page waits 120 seconds,
/// and the upload is part of that.
const LONGEST_WAIT: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 45 });

pub fn line_of(connection: Source) -> Arc<Mutex<()>> {
    let mut all = CONNECTIONS.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|_, line| line.strong_count() > 0);
    if let Some(line) = all.get(&connection).and_then(Weak::upgrade) {
        return line;
    }
    let line = Arc::default();
    all.insert(connection, Arc::downgrade(&line));
    line
}

/// Opens the picture and saves it as a new one, away from the threads that answer requests. Who waits too long is asked
/// to send it again. Nothing is written until then, so the same Idempotency-Key still works.
/// Every picture that is sent to the app goes through here, also those of the settings.
pub async fn made_anew(
    connection: Source,
    bytes: Bytes,
    take: impl FnOnce(&[u8]) -> Result<Picture, PictureError> + Send + 'static,
) -> Result<Result<Picture, PictureError>, Problem> {
    let large = pictures::look(&bytes).is_ok_and(|pixels| pixels > pictures::ORDINARY_PIXELS);
    let places = if large { &LARGE } else { &ORDINARY };
    let turn = timeout(LONGEST_WAIT, async {
        let own = line_of(connection).lock_owned().await;
        places.acquire().await.map(|place| (own, place))
    });
    let turn = turn.await.map_err(|_| {
        let message =
            "Many players are sending proof right now. Please send yours again in a moment.";
        Problem::new(StatusCode::SERVICE_UNAVAILABLE, "busy", message)
    })?;
    let turn = turn.map_err(|_| Problem::broken("pictures"))?;
    let work = tokio::task::spawn_blocking(move || {
        let picture = take(&bytes);
        // Given back when the work is done, also when nobody waits for the answer any more.
        drop(turn);
        picture
    });
    work.await.map_err(|_| Problem::broken("picture"))
}
