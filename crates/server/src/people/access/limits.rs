//! Limits for each internet connection (NFR-19), and wrong passwords for emails that nobody here has. All of it only
//! in memory: internet addresses are never written down.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::{HeaderMap, Method};
use governor::clock::Clock as _;
use governor::middleware::NoOpMiddleware;
use governor::state::keyed::DashMapStateStore;
use governor::{Quota, RateLimiter};
use jiff::Timestamp;
use rules::{LOCKED_FOR, LoginState, WRONG_PASSWORDS};

use crate::clock::Clock;
use crate::config::Settings;
use crate::{App, Problem, auth};

/// The app's clock for governor, so that tests can let time pass. It never goes back: a computer whose clock is set
/// right would otherwise refuse everybody until the old time is reached again.
#[derive(Clone)]
struct Ticks(Clock, Arc<AtomicU64>);

impl governor::clock::Clock for Ticks {
    type Instant = Duration;

    fn now(&self) -> Duration {
        let now = self.0.now().as_millisecond().unsigned_abs();
        Duration::from_millis(self.1.fetch_max(now, Ordering::Relaxed).max(now))
    }
}

/// None: the host did not say where the request came from. All of those share one limit.
type Source = Option<IpAddr>;
type Limiter = RateLimiter<Source, DashMapStateStore<Source>, Ticks, NoOpMiddleware<Duration>>;

pub struct Limits {
    signing_in: Limiter,
    holds: Limiter,
    proofs: Limiter,
    others: Limiter,
    strangers: Mutex<HashMap<Vec<u8>, (i16, Timestamp)>>,
}

const MINUTE: Duration = Duration::from_secs(60);
// ponytail: after this many unknown emails the count starts anew. A flood could then tell which emails exist, but
// never open an account; count them in the database if that ever matters.
const STRANGERS: usize = 50_000;

impl Limits {
    /// `times` raises every limit: 1 on the live site.
    pub fn new(clock: &Clock, times: u32) -> Self {
        let ticks = Ticks(clock.clone(), Arc::default());
        let limiter = |count: u32, within: Duration| {
            let count = NonZeroU32::new(count.saturating_mul(times)).unwrap_or(NonZeroU32::MIN);
            let quota = Quota::with_period(within / count.get()).expect("longer than nothing");
            let store = DashMapStateStore::default();
            Limiter::new(quota.allow_burst(count), store, ticks.clone())
        };
        Self {
            signing_in: limiter(20, MINUTE),
            holds: limiter(10, 10 * MINUTE),
            proofs: limiter(10, 10 * MINUTE),
            others: limiter(600, MINUTE),
            strangers: Mutex::default(),
        }
    }

    /// Err: how many seconds to wait.
    pub fn take(&self, method: &Method, path: &str, from: Source) -> Result<(), u64> {
        let limiter = match path {
            _ if method != Method::POST => &self.others,
            // Everything where a password, a code or an email address can be tried out.
            "/api/staff/sign-in"
            | "/api/staff/password"
            | "/api/staff/password/forgot"
            | "/api/staff/link" => &self.signing_in,
            "/api/bookings" => &self.holds,
            "/api/booking/proof" => &self.proofs,
            _ => &self.others,
        };
        limiter
            .check_key(&from)
            .map_err(|until| until.wait_time_from(limiter.clock().now()).as_secs() + 1)
    }

    /// Unknown emails lock after five tries like known ones. Otherwise the lock would tell who works here.
    pub fn take_try_of_stranger(&self, email: &str, now: Timestamp) -> Result<i16, Problem> {
        let mut all = self
            .strangers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if all.len() >= STRANGERS {
            all.clear();
        }
        let (tries, last) = all.entry(auth::hash(email)).or_insert((0, now));
        let full = *tries >= WRONG_PASSWORDS;
        let locked_until = full.then(|| *last + LOCKED_FOR);
        if rules::login_state(locked_until, now) != LoginState::Open {
            return Err(super::sign_in::locked());
        }
        (*tries, *last) = (if full { 1 } else { *tries + 1 }, now);
        Ok(*tries)
    }

    fn all(&self) -> [&Limiter; 4] {
        [&self.signing_in, &self.holds, &self.proofs, &self.others]
    }

    fn forget_old(&self) {
        for limiter in self.all() {
            limiter.retain_recent();
            limiter.shrink_to_fit();
        }
    }
}

/// The load test may raise the limits on the test copy, and browser tests may in the program that is built for them.
/// Never the live site.
pub fn times(settings: &Settings, test_program: bool) -> u32 {
    if settings.test_copy || test_program {
        settings.limit_factor.max(1)
    } else {
        1
    }
}

/// Addresses that asked for nothing lately leave the memory.
pub async fn forget_addresses(app: &App) -> Result<(), Problem> {
    app.limits.forget_old();
    Ok(())
}

/// Where a request comes from, only by the header that the host sets. An IPv6 connection has a whole /64 network
/// for itself, so that counts as one address.
pub fn client_address(app: &App, headers: &HeaderMap) -> Option<IpAddr> {
    let all = headers.get_all(&app.settings.client_address_header);
    let address = all.iter().next_back()?.to_str().ok()?.trim();
    Some(match address.parse().ok()? {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & (!0 << 64))),
        },
        v4 => v4,
    })
}
