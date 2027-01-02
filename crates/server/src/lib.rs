//! The booking app of pickleball venues. Everything but `venues` works for one of them at a time.
//!
//! Who does what: `public` is for players, `desk` for the counter, `sales` for invoices and totals, `people` for
//! signing in, settings, the log and privacy, `mail` for emails, `copies` for the copies outside, `observe` for
//! health, counters and logs. The rules themselves are in the crate `rules`.

pub mod activity;
pub mod auth;
pub mod bookings;
pub mod clock;
pub mod config;
pub mod copies;
pub mod desk;
pub mod error;
pub mod mail;
pub mod observe;
pub mod once;
pub mod pages;
pub mod people;
pub mod public;
pub mod routes;
pub mod sales;
pub mod venue;
pub mod venues;
pub mod worker;

#[cfg(test)]
pub mod testkit;

use std::sync::{Arc, Mutex};

pub use error::Problem;
use jiff::civil::{Date, date};

/// Every change to the tables that this version knows.
pub static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// What every request and every background job gets: one venue, with its own database and address.
#[derive(Clone)]
pub struct App {
    /// The name of its database. Empty for the first venue.
    pub name: Arc<str>,
    /// All venues of this installation. Empty when nobody has brought them together, as in most tests.
    venues: Arc<[App]>,
    pub db: sqlx::PgPool,
    pub clock: clock::Clock,
    pub settings: Arc<config::Settings>,
    /// For the three services the app calls: Resend, the bucket for copies, the watcher.
    pub http: reqwest::Client,
    /// Counts what each internet connection asks for.
    pub limits: Arc<people::access::Limits>,
    /// Every document issued before this day was looked at by `sales::make_files`.
    pub files_since: Arc<Mutex<Date>>,
    /// Held by the download of everything that is running.
    pub everything: Arc<tokio::sync::Mutex<()>>,
    /// Who has it may do a round of a job. See `worker`.
    turns: Arc<tokio::sync::Semaphore>,
}

impl App {
    /// The clock runs; tests stop it with `clock.freeze`.
    pub fn new(db: sqlx::PgPool, settings: config::Settings, http: reqwest::Client) -> Self {
        let clock = clock::Clock::default();
        let limits = people::access::Limits::new(&clock, settings.limits_times());
        Self {
            name: "".into(),
            venues: [].into(),
            db,
            clock,
            settings: Arc::new(settings),
            http,
            limits: Arc::new(limits),
            files_since: Arc::new(Mutex::new(date(2000, 1, 1))),
            everything: Arc::default(),
            turns: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }

    /// Its owners also run the installation, on the page "Venues".
    pub fn is_first(&self) -> bool {
        self.name.is_empty()
    }

    /// Every venue of this installation, for what stands for all of them. Nothing of one may reach the pages, emails or
    /// copies of another.
    pub fn all(&self) -> &[App] {
        if self.venues.is_empty() {
            std::slice::from_ref(self)
        } else {
            &self.venues
        }
    }
}

/// The whole website of one venue: calls, health pages and the pages themselves.
pub fn website(app: App) -> axum::Router {
    let inside = routes::all(&app).router.fallback(pages::serve);
    people::access::outside::around(&app, inside)
        // The outermost, so that refused requests are counted too.
        .layer(axum::middleware::from_fn_with_state(
            app.name.clone(),
            observe::logs::request,
        ))
        .with_state(app)
}
