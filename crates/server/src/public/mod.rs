//! What players see and do: free hours, holds, the private booking page, proof.

use axum::extract::DefaultBodyLimit;
use axum::handler::Handler;
use axum::http::Method;

use crate::routes::{Routes, Who};

mod about;
mod booking;
mod days;
mod hold;
pub(crate) mod picture_line;
mod proof;

pub use hold::forget_connections;
pub use picture_line::made_anew;

#[cfg(test)]
pub mod tests;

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
