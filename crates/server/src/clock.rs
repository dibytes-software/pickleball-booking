//! The one place that knows what time it is. SQL never says now().

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use jiff::Timestamp;

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// The server's clock. With the feature `test-clock`, tests can set it. TEST_CLOCK=<moment> does so from the start, also
/// for commands, which would otherwise work at the time of the computer.
#[derive(Clone)]
pub struct Clock {
    #[cfg(any(test, feature = "test-clock"))]
    set: std::sync::Arc<std::sync::Mutex<Option<Set>>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            #[cfg(any(test, feature = "test-clock"))]
            set: std::sync::Arc::new(std::sync::Mutex::new(Set::from_environment())),
        }
    }
}

#[cfg(any(test, feature = "test-clock"))]
#[derive(Clone, Copy)]
struct Set {
    at: Timestamp,
    /// Runs on from here; a frozen clock has none.
    since: Option<Instant>,
}

#[cfg(any(test, feature = "test-clock"))]
impl Set {
    fn running(at: Timestamp) -> Self {
        Self {
            at,
            since: Some(Instant::now()),
        }
    }

    fn from_environment() -> Option<Self> {
        let at = std::env::var("TEST_CLOCK").ok()?;
        Some(Self::running(at.parse().expect("TEST_CLOCK is a moment")))
    }
}

impl Clock {
    pub fn now(&self) -> Timestamp {
        #[cfg(any(test, feature = "test-clock"))]
        if let Some(set) = *self.set.lock().expect("clock") {
            let gone = set.since.map(|i| i.elapsed()).unwrap_or_default();
            return set.at + gone;
        }
        Timestamp::now()
    }

    /// Time that only ever goes on, for measuring how long ago something was. The time of day can be set ahead and back
    /// at the host; this one does not notice. A clock that a test has set goes by what the test says.
    pub fn running(&self) -> Duration {
        #[cfg(any(test, feature = "test-clock"))]
        if self.set.lock().expect("clock").is_some() {
            return Duration::from_millis(self.now().as_millisecond().unsigned_abs());
        }
        START.elapsed()
    }

    /// Stands still at this moment until it is set again.
    #[cfg(any(test, feature = "test-clock"))]
    pub fn freeze(&self, at: Timestamp) {
        *self.set.lock().expect("clock") = Some(Set { at, since: None });
    }

    /// Goes on from this moment.
    #[cfg(any(test, feature = "test-clock"))]
    pub fn run_from(&self, at: Timestamp) {
        *self.set.lock().expect("clock") = Some(Set::running(at));
    }
}
