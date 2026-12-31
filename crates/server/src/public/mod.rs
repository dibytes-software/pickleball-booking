//! What players see and do: free hours, holds, the private booking page, proof.

use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::handler::Handler;
use axum::http::Method;
use tokio::sync::Semaphore;

use crate::routes::{Routes, Who};

mod about;
mod booking;
mod days;
mod hold;
mod proof;

pub use hold::forget_connections;
pub use proof::made_anew;

#[cfg(test)]
pub mod tests;

/// Pictures that are opened and made anew at the same moment. The largest one needs 320 MB or more while it is open.
const PICTURES_AT_ONCE: usize = 1;

/// What the requests of all players have in common. It lives in memory only.
#[derive(Clone)]
pub struct Shared {
    holds: hold::ByConnection,
    pub(crate) pictures: Arc<Semaphore>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            holds: Default::default(),
            pictures: Arc::new(Semaphore::new(PICTURES_AT_ONCE)),
        }
    }
}

pub fn routes(routes: Routes) -> Routes {
    use Who::{BookingLink, Everyone};
    // The only address of players that takes a large body.
    let send_proof = proof::send.layer(DefaultBodyLimit::max(proof::MAX_BODY));
    routes
        .on(Everyone, Method::GET, "/api/venue", about::venue)
        .on(Everyone, Method::GET, "/api/pictures/{id}", about::picture)
        .on(Everyone, Method::GET, "/api/days/{day}", days::day)
        .on(Everyone, Method::POST, "/api/quote", hold::quote)
        .on(Everyone, Method::POST, "/api/bookings", hold::hold)
        .on(BookingLink, Method::GET, "/api/booking", booking::booking)
        .on(BookingLink, Method::POST, "/api/booking/proof", send_proof)
        .on(
            BookingLink,
            Method::GET,
            "/api/booking/documents/{id}",
            booking::document,
        )
        .on(BookingLink, Method::GET, "/api/booking/qr.png", booking::qr)
}
