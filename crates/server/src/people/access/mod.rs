//! Signing in, passwords, email links, the second step, staff accounts, limits and headers.

use axum::http::Method;
use jiff::Timestamp;
use serde_json::json;
use sqlx::PgConnection;

use crate::App;
use crate::mail::{self, Letter};
use crate::routes::{Routes, Who};

mod codes;
mod first;
mod limits;
mod links;
pub mod outside;
mod passwords;
mod sign_in;
mod staff;
mod strangers;

#[cfg(test)]
mod rights;
#[cfg(test)]
mod tests;

pub use codes::{new_backup_codes, second_step};
pub use limits::{Limits, Source, client_address, forget_addresses};
pub use sign_in::TRIES_LAST;
pub use staff::{first_owner, has_owner, must_be_owner, read_owner};

pub fn routes(routes: Routes) -> Routes {
    let (get, post, put) = (Method::GET, Method::POST, Method::PUT);
    routes
        .on(
            Who::Everyone,
            post.clone(),
            "/api/staff/sign-in",
            sign_in::sign_in,
        )
        .on(
            Who::Everyone,
            post.clone(),
            "/api/staff/sign-out",
            sign_in::sign_out,
        )
        .on(
            Who::StaffPasswordDue,
            get.clone(),
            "/api/staff/me",
            sign_in::me,
        )
        .on(
            Who::StaffPasswordDue,
            post.clone(),
            "/api/staff/password",
            sign_in::change_password,
        )
        .on(
            Who::Everyone,
            post.clone(),
            "/api/staff/password/forgot",
            links::forgot,
        )
        .on(Who::Checked, post.clone(), "/api/staff/first", first::first)
        .on(Who::Checked, get.clone(), "/api/staff/link", links::look)
        .on(Who::Checked, get, "/api/staff/link/qr.png", links::qr)
        .on(
            Who::Checked,
            post.clone(),
            "/api/staff/link",
            links::use_link,
        )
        .on(
            Who::OwnerWithCode,
            post.clone(),
            "/api/staff/settings/staff",
            staff::add,
        )
        .on(
            Who::OwnerWithCode,
            put,
            "/api/staff/settings/staff/{id}",
            staff::change,
        )
        .on(
            Who::OwnerWithCode,
            post,
            "/api/staff/settings/staff/{id}/invite",
            staff::invite,
        )
}

/// Before the start: what is set has to fit together and to the database.
pub async fn check_settings(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let url = &app.settings.public_url;
    let address = reqwest::Url::parse(url).map(|url| url.origin().ascii_serialization());
    if address.as_deref().ok() != Some(url.as_str()) {
        return Err(
            "PUBLIC_URL has to look like https://courts.example, without a slash at the end".into(),
        );
    }
    codes::check_key(app).await
}

/// "Changes to where players pay and who works here" go to every active owner by email. Call this for payment
/// accounts too, inside the transaction. `what` is a whole sentence.
pub async fn tell_owners(db: &mut PgConnection, now: Timestamp, what: &str) -> sqlx::Result<()> {
    let owners = sqlx::query!(
        "select id, email as \"email!\" from staff
         where role = 'owner' and switched_off_at is null and email is not null order by id"
    )
    .fetch_all(&mut *db)
    .await?;
    for owner in owners {
        let letter = Letter {
            kind: "account_changed",
            to: &owner.email,
            staff: Some(owner.id),
            data: json!({"what": what}),
            ..Letter::default()
        };
        mail::queue(db, now, letter).await?;
    }
    Ok(())
}
