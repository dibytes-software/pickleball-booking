//! The page "Venues" at the address of the first venue. Its owners run the installation: they add venues for others, and
//! see of each only what its public page says and whether its owner has come. To the other venues this page does not
//! exist.

use std::time::Duration;

use axum::extract::State;
use axum::http::Method;
use axum::{Extension, Json};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{beside, host};
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::people::access;
use crate::routes::{Routes, Who};
use crate::{App, Problem};

pub fn routes(routes: Routes) -> Routes {
    let path = "/api/staff/venues";
    routes
        .on(Who::Owner, Method::GET, path, list)
        .on(Who::OwnerWithCode, Method::POST, path, add)
}

/// So long the page waits for the database of one of the venues.
const PATIENCE: Duration = Duration::from_secs(3);

/// `Venues` in web/src/lib/api.ts.
#[derive(Serialize)]
pub struct Venues {
    /// New names stand in front of this: "booking.example".
    home: String,
    /// So many more venues fit in.
    places: i64,
    venues: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    address: String,
    /// Its name in the copies and in the log.
    database: String,
    trade_name: Option<String>,
    state: Stage,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Stage {
    /// Just added. Within seconds it answers at its address.
    Opening,
    /// Its database does not answer.
    Away,
    /// Nobody can sign in as its owner: the link was not used yet, or the only owner has lost everything.
    WaitsForOwner,
    /// Its owner has come, and booking is not open yet.
    Setup,
    Open,
}

async fn list(State(app): State<App>) -> Result<Json<Venues>, Problem> {
    only_at_home(&app)?;
    let places = sqlx::query_scalar!("select count(*) as \"n!\" from venue_place where ready")
        .fetch_one(&app.db)
        .await?;
    let others = super::others(&app.db).await?;
    let lines = others.into_iter().map(|(database, address)| {
        let its = app.all().iter().find(|venue| *venue.name == *database);
        async move {
            let (trade_name, state) = match its {
                Some(its) => look(its).await,
                None => (None, Stage::Opening),
            };
            Line {
                address,
                database,
                trade_name,
                state,
            }
        }
    });
    Ok(Json(Venues {
        home: host(&app.settings.public_url).to_owned(),
        places,
        venues: join_all(lines).await,
    }))
}

async fn look(its: &App) -> (Option<String>, Stage) {
    let row = sqlx::query!(
        r#"select (select trade_name from venue) as "trade_name?",
             exists (select from venue where opened_at is not null) as "open!",
             exists (select from staff where role = 'owner' and switched_off_at is null
               and password_hash is not null and totp_secret is not null) as "owner!""#
    )
    .fetch_one(&its.db);
    match tokio::time::timeout(PATIENCE, row).await {
        Ok(Ok(row)) => {
            let state = match (row.open, row.owner) {
                (_, false) => Stage::WaitsForOwner,
                (true, true) => Stage::Open,
                (false, true) => Stage::Setup,
            };
            (row.trade_name, state)
        }
        _ => (None, Stage::Away),
    }
}

#[derive(Deserialize)]
pub struct AddRequest {
    /// "north", which stands in front of the address of the first venue, or a whole address: "courts.example".
    address: String,
    /// Of its first owner.
    name: String,
    email: String,
    /// The button "New link" beside a venue that waits for its owner.
    #[serde(default)]
    again: bool,
}

#[derive(Serialize)]
pub struct Added {
    address: String,
    /// Opens the page on which the owner sets a password. Shown once and never saved.
    link: String,
}

/// Adds a venue, or makes a new link for one whose owner has not come yet. That ends the link of before, so it is asked
/// for with `again` and never by typing an address twice. It also finishes what was cut off. So this takes no
/// Idempotency-Key, whose answer would be kept with the link in it.
async fn add(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    Json(form): Json<AddRequest>,
) -> Result<Json<Added>, Problem> {
    only_at_home(&app)?;
    let person = access::read_owner(&form.name, &form.email);
    let address = match (whole(&app.settings.public_url, &form.address), person) {
        (Ok(address), Ok(_)) => address,
        (wrong, person) => {
            let mut fields = person.err().map(|p| p.fields).unwrap_or_default();
            fields.extend(wrong.err().map(|fix| ("address", fix.to_owned())));
            return Err(Problem::fields(fields));
        }
    };
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    // Locks the owners, so that two of them cannot add the same address at the same moment.
    access::must_be_owner(&mut tx, &me).await?;
    let there = sqlx::query_scalar!(
        "select database from other_venue where address = $1",
        address
    )
    .fetch_optional(&mut *tx)
    .await?;
    if there.is_some() != form.again {
        let fix = if form.again {
            "This venue is not in the list any more."
        } else {
            "This address is in the list already. Does its owner need a new link? Press \"New link\" there."
        };
        return Err(Problem::fields([("address", fix.to_owned())].into()));
    }
    let (database, action, did) = match there {
        Some(database) => (database, "venues.invited", "made a new link for"),
        None => {
            let place = sqlx::query_scalar!("select open_venue($1)", address)
                .fetch_one(&mut *tx)
                .await?;
            let message = "Every place for a venue is taken. The person who looks after this site can make more: docs/RUNBOOK.md, part 11.";
            let place = place.ok_or_else(|| Problem::conflict("no_place", message))?;
            (place, "venues.added", "added")
        }
    };
    // Before anything is said or written: a venue that has an owner is no longer ours to give away.
    let its = beside(&app, &database, &address, 1);
    if access::has_owner(&its.db).await? {
        let message =
            "This venue has an owner already. Owners add other people under Settings, Staff.";
        return Err(Problem::conflict("owner_exists", message));
    }
    let what = format!("{} {did} the venue {}.", me.name, host(&address));
    access::tell_owners(&mut tx, now, &what).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action,
        booking: None,
        old: None,
        new: Some(json!({"address": address, "database": database})),
        reason: None,
    };
    activity::write(&mut tx, now, entry).await?;
    tx.commit().await?;
    let link = access::first_owner(&its, &form.name, &form.email).await?;
    Ok(Json(Added { address, link }))
}

fn only_at_home(app: &App) -> Result<(), Problem> {
    if app.is_first() {
        Ok(())
    } else {
        Err(Problem::not_found())
    }
}

/// The whole address for what was typed, or how to put it right.
pub(super) fn whole(home: &str, typed: &str) -> Result<String, &'static str> {
    let (scheme, home) = home.split_once("://").unwrap_or(("https", home));
    let typed = typed.trim().to_ascii_lowercase();
    let typed = typed.split_once("://").map_or(&*typed, |(_, rest)| rest);
    let typed = typed.strip_suffix('/').unwrap_or(typed);
    let at = if typed.contains('.') {
        typed.to_owned()
    } else {
        format!("{typed}.{home}")
    };
    if at == home {
        return Err("This is the address of this page. Type another name.");
    }
    let (names, port) = at.split_once(':').unwrap_or((&at, ""));
    let good = |name: &str| {
        (1..=63).contains(&name.len())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !name.starts_with('-')
            && !name.ends_with('-')
    };
    let address = format!("{scheme}://{at}");
    let url = reqwest::Url::parse(&address).map(|url| url.origin().ascii_serialization());
    let fits = names.len() <= 200
        && names.split('.').all(good)
        && port.chars().all(|c| c.is_ascii_digit())
        && url.as_deref().ok() == Some(&*address);
    if fits {
        Ok(address)
    } else {
        Err("Use small letters, digits and -, such as north")
    }
}
