//! Limits for each internet connection (NFR-19), and wrong tries that do not belong to signing in as somebody. All of
//! it only in memory: internet addresses are never written down.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::http::{HeaderMap, Method};
use governor::clock::Clock as _;
use governor::middleware::NoOpMiddleware;
use governor::state::keyed::DashMapStateStore;
use governor::{Quota, RateLimiter};
use jiff::Timestamp;
use rules::{LOCKED_FOR, LoginState, WRONG_PASSWORDS};

use crate::clock::Clock;

use crate::{App, Problem};

/// The app's clock for governor, so that tests can let time pass. It never goes back, because governor would refuse
/// everybody until the old time is reached again.
// ponytail: after a jump ahead that is taken back, addresses get one more full share and then wait for the rest of
// the jump. Clocks of hosts are moved in small steps; if it ever happens, a restart ends it.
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
pub type Source = Option<IpAddr>;
type Limiter = RateLimiter<Source, DashMapStateStore<Source>, Ticks, NoOpMiddleware<Duration>>;

pub struct Limits {
    signing_in: Limiter,
    holds: Limiter,
    proofs: Limiter,
    others: Limiter,
    emails: Limiter,
    /// Emails that nobody here has, by their hash. They lock like known ones; otherwise the lock would tell who
    /// works here.
    pub strangers: Tries<Vec<u8>>,
    /// Codes and old passwords typed with a session or a link, by the number of the person. Counted apart from
    /// signing in: whoever knows the owner's email can lock that, and must not stop the owner at work.
    pub inside: Tries<i32>,
}

const MINUTE: Duration = Duration::from_secs(60);
/// Emails to players that one venue may send in a day. A busy day has 130. All venues send through one account, so none
/// may use it up for the others.
/// ponytail: a restart gives a full share again. Count them in the database if somebody ever needs more than one.
const EMAILS_A_DAY: u32 = 1000;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
// ponytail: after this many unknown emails, and after a restart, their count starts anew, and that of staff does not.
// And only the lock of a real person ends early, by a reset link. Someone who watches for that could learn which
// emails exist, but never open an account; count strangers in the database if that ever matters.
const MOST: usize = 50_000;

/// Wrong tries: the fifth locks for 15 minutes.
pub struct Tries<K>(Mutex<HashMap<K, (i16, Timestamp)>>);

impl<K: Eq + Hash> Tries<K> {
    fn all(&self) -> MutexGuard<'_, HashMap<K, (i16, Timestamp)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts a try before anything is compared. Answers how many there are now, or "locked".
    pub fn take(&self, who: K, now: Timestamp) -> Result<i16, Problem> {
        let mut all = self.all();
        if all.len() >= MOST {
            all.clear();
        }
        let (tries, last) = all.entry(who).or_insert((0, now));
        let full = *tries >= WRONG_PASSWORDS;
        let locked_until = full.then(|| *last + LOCKED_FOR);
        if rules::login_state(locked_until, now) != LoginState::Open {
            return Err(super::sign_in::locked());
        }
        (*tries, *last) = (if full { 1 } else { *tries + 1 }, now);
        Ok(*tries)
    }

    /// The try was not wrong.
    pub fn give_back(&self, who: &K) {
        if let Some((tries, _)) = self.all().get_mut(who) {
            *tries = (*tries - 1).max(0);
        }
    }

    /// Somebody signed in, so that one count began anew. The same has to happen to unknown emails now and then, or
    /// only those of people who work here would ever do it. So each unknown email follows one person, by a hash that
    /// is different after each start: nobody outside can work out whom. A lock stays, because behind one nobody
    /// could have signed in.
    pub fn follow(&self, place: u64, people: u64) {
        let mut all = self.all();
        let hasher = all.hasher().clone();
        all.retain(|who, (tries, _)| {
            *tries >= WRONG_PASSWORDS || hasher.hash_one(who) % people.max(1) != place
        });
    }

    /// Everything was right: the count starts anew.
    pub fn forget(&self, who: &K) {
        self.all().remove(who);
    }
}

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
            emails: limiter(EMAILS_A_DAY, DAY),
            strangers: Tries(Mutex::default()),
            inside: Tries(Mutex::default()),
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

    /// Takes one email to a player from the share of this day. False: nothing is left of it.
    pub fn email(&self) -> bool {
        self.emails.check_key(&None).is_ok()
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

/// Addresses that asked for nothing lately leave the memory.
pub async fn forget_addresses(app: &App) -> Result<(), Problem> {
    app.limits.forget_old();
    Ok(())
}

/// Where a request comes from, only by the header that the host sets: if a visitor sent the same one, the host's
/// stands behind it. An IPv6 connection has a whole /64 network for itself, so that counts as one address.
pub fn client_address(app: &App, headers: &HeaderMap) -> Source {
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
