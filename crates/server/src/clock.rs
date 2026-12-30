//! The one place that knows what time it is. SQL never says now().

use jiff::Timestamp;

/// The server's clock. With the feature `test-clock`, tests can set it. TEST_CLOCK=<moment> does so from the start, also
/// for the command `owner`, whose link would otherwise be made at the time of the computer.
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
    since: Option<std::time::Instant>,
}

#[cfg(any(test, feature = "test-clock"))]
impl Set {
    fn running(at: Timestamp) -> Self {
        Self {
            at,
            since: Some(std::time::Instant::now()),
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
