//! Many venues in one installation. Each has a database of its own with the same tables, and an address of its own. The
//! first is the one in DATABASE_URL and PUBLIC_URL; its table `other_venue` lists the others. Its owners add them on the
//! page "Venues" (`page`), in databases that `places` has made in advance.
//!
//! An `App` belongs to one venue, and so does everything that takes one: pages, sessions, jobs, emails, copies. Only what
//! stands for the whole installation looks at `App::all`: signals to the watcher, counters, delivery reports.

mod page;
mod places;
#[cfg(test)]
pub(crate) mod tests;

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use futures_util::future::join_all;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgExecutor, PgPool};
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tower::ServiceExt;

pub use page::routes;
pub use places::migrate;

use crate::clock::Clock;
use crate::config::Settings;
use crate::people::access;
use crate::{App, website, worker};

/// What the host, the counters and Resend call. They know the installation and not a venue, so any address will do.
const FOR_ALL: [&str; 3] = ["/healthz", "/metrics", "/hooks/resend"];
/// Each venue has a monitor that asks for this. It has to notice when its venue is not served any more, so here no venue
/// answers for another, not even an only one.
const READY: &str = "/readyz";

/// So long the start waits for the database of one of the others.
const PATIENCE: Duration = Duration::from_secs(10);
/// So often the running program looks whether a venue was added or has left.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

type Failed = Box<dyn Error>;
/// The host part of each address, and the website there.
type Sites = Arc<[(String, Router)]>;

/// Every venue of this installation, ready to work, the first one first.
pub async fn open(settings: Settings, clock: Clock) -> Result<Vec<App>, Failed> {
    // PostgreSQL plans for a disk with a moving arm unless it is told otherwise, and then reads whole tables where an
    // index is faster.
    let login: PgConnectOptions = settings.database_url.parse()?;
    let login = login.options([("random_page_cost", "1.1")]);
    // After both have restarted, PostgreSQL may need longer than the app. A pool waits for it, a single connection not.
    let first = PgPoolOptions::new().max_connections(1);
    let first = first.connect_with(login.clone()).await?;
    let list = others(&first).await?;
    let most = connections(&first).await?;
    first.close().await;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let share = at_once(most, 1 + list.len());
    let first = App {
        clock,
        ..App::new(pool(share).connect_lazy_with(login), settings, http)
    };
    access::check_settings(&first).await?;
    Ok(with_others(&[first], &list, most).await)
}

/// The first venue and the ones on this list. Those that are open already stay as they are, with their connections and
/// what their limits have counted. Opened anew beside the ones of before, all of them would need twice as many
/// connections for a while. So a venue keeps the share that it began with until the next start.
async fn with_others(open: &[App], list: &[(String, String)], connections: i64) -> Vec<App> {
    let share = at_once(connections, 1 + list.len());
    let is = |app: &App, (database, address): &(String, String)| {
        *app.name == **database && app.settings.public_url == *address
    };
    // Not with what it knew of the others, or one that has left would never be closed.
    let alone = |app: &App| App {
        venues: [].into(),
        ..app.clone()
    };
    let venue = |venue: &(String, String)| match open.iter().find(|app| is(app, venue)) {
        Some(app) => alone(app),
        None => beside(&open[0], &venue.0, &venue.1, share),
    };
    let apps: Vec<App> = std::iter::once(alone(&open[0]))
        .chain(list.iter().map(venue))
        .collect();
    let new = (apps.iter().skip(1)).filter(|app| !open.iter().any(|old| old.name == app.name));
    let checks = new.map(|app| async move {
        // Trouble at one venue must not keep the others closed. Its own pages and jobs go on saying that it is broken.
        let checked = tokio::time::timeout(PATIENCE, access::check_settings(app)).await;
        if !matches!(checked, Ok(Ok(()))) {
            tracing::error!(
                venue = &*app.name,
                "SECRET_KEY does not fit this venue, or its database is away"
            );
        }
    });
    join_all(checks).await;
    together(apps)
}

/// Database and address of every venue but the first.
async fn others(first: &PgPool) -> sqlx::Result<Vec<(String, String)>> {
    let list = sqlx::query!("select database, address from other_venue order by database")
        .fetch_all(first)
        .await?;
    Ok(list.into_iter().map(|v| (v.database, v.address)).collect())
}

/// Another venue of the same installation, with connections of its own.
fn beside(first: &App, database: &str, address: &str, most: u32) -> App {
    let login = first.db.connect_options().as_ref().clone();
    let settings = Settings {
        public_url: address.to_owned(),
        ..(*first.settings).clone()
    };
    App {
        name: database.into(),
        clock: first.clock.clone(),
        ..App::new(
            pool(most).connect_lazy_with(login.database(database)),
            settings,
            first.http.clone(),
        )
    }
}

/// Serves every venue and does its work, until `stop` turns true. A venue that is added is there within seconds, and one
/// that has left is gone, without a restart. The jobs of all of them start anew, and those of before finish what they are
/// doing, as at an update.
pub async fn run(
    settings: Settings,
    mut stop: watch::Receiver<bool>,
) -> Result<(Router, JoinHandle<()>), Failed> {
    let mut apps = open(settings, Clock::default()).await?;
    let (show, shown) = watch::channel(sites(&apps));
    let (mut end, ended) = watch::channel(false);
    let mut jobs = worker::start(&apps, &ended);
    let mut before = JoinSet::new();
    let work = async move {
        loop {
            let list = async {
                tokio::time::sleep(LOOK_AGAIN).await;
                others(&apps[0].db).await
            };
            let list = tokio::select! {
                _ = stop.changed() => break,
                list = list => list,
            };
            // While the database is away nothing changes. /readyz says that it is.
            let Ok(list) = list else { continue };
            if same(&apps, &list) {
                continue;
            }
            let Ok(most) = connections(&apps[0].db).await else {
                continue;
            };
            let next = with_others(&apps, &list, most).await;
            tracing::info!(venues = next.len(), "the list of venues has changed");
            let (next_end, ended) = watch::channel(false);
            let next_jobs = worker::start(&next, &ended);
            show.send_replace(sites(&next));
            end.send_replace(true);
            before.spawn(std::mem::replace(&mut jobs, next_jobs).join_all());
            (end, apps) = (next_end, next);
        }
        end.send_replace(true);
        jobs.join_all().await;
        before.join_all().await;
    };
    Ok((served(shown), tokio::spawn(work)))
}

fn same(apps: &[App], list: &[(String, String)]) -> bool {
    let open = apps.iter().skip(1);
    open.map(|app| (&*app.name, &*app.settings.public_url))
        .eq(list
            .iter()
            .map(|(database, address)| (&**database, &**address)))
}

/// How many connections PostgreSQL takes, without some for itself, for `migrate` and for a person who looks at it.
async fn connections(db: impl PgExecutor<'_>) -> sqlx::Result<i64> {
    let most = r#"select current_setting('max_connections')::bigint - 10 as "n!""#;
    sqlx::query_scalar(most).fetch_one(db).await
}

/// How many of them a venue may use at once, so that a busy one leaves enough for the others. Half of them is for a
/// second copy of the app, which runs beside the first during an update. Less than 4 would make a venue slow, so many
/// venues can ask for more than there are. Then one waits until another gives some back.
fn at_once(connections: i64, venues: usize) -> u32 {
    let share = connections / 2 / i64::try_from(venues).unwrap_or(i64::MAX);
    u32::try_from(share).unwrap_or(0).clamp(4, 20)
}

/// For so many venues there is room. One where nothing happens keeps one connection for its jobs, and during an update
/// two. The third is for visitors.
fn room(connections: i64) -> i64 {
    connections / 3
}

/// The jobs of a venue use its connections in turn, each of them every few seconds, so none is ever idle for long. If
/// they did not end by themselves, a venue that was busy once would keep all of them for good.
fn pool(most: u32) -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(most)
        .max_lifetime(Duration::from_secs(20))
}

/// Each of them knows all of them.
pub(crate) fn together(apps: Vec<App>) -> Vec<App> {
    let all: Arc<[App]> = apps.clone().into();
    let knows = |app| App {
        venues: all.clone(),
        ..app
    };
    apps.into_iter().map(knows).collect()
}

/// The websites of all venues. The address that was asked for says which one answers, and that one looks up sessions and
/// private links in its own database. So they open nothing at another venue. An only venue answers at every address.
fn sites(apps: &[App]) -> Sites {
    let site = |app: &App| {
        let at = host(&app.settings.public_url).to_owned();
        (at, website(app.clone()))
    };
    apps.iter().map(site).collect()
}

/// Each request goes to the sites that are shown at that moment, and stays there until it is answered.
fn served(shown: watch::Receiver<Sites>) -> Router {
    Router::new().fallback(move |request: Request| {
        let site = find(&shown.borrow(), &request).cloned();
        async move {
            match site {
                Some(site) => site.oneshot(request).await.into_response(),
                None => {
                    let says = "There is no venue at this address.";
                    let never = [(header::CACHE_CONTROL, "no-store")];
                    (StatusCode::NOT_FOUND, never, says).into_response()
                }
            }
        }
    })
}

fn find<'a>(sites: &'a [(String, Router)], request: &Request) -> Option<&'a Router> {
    let named = request.headers().get(header::HOST);
    let asked = named
        .and_then(|host| host.to_str().ok())
        .or_else(|| request.uri().authority().map(|host| host.as_str()))
        .unwrap_or_default();
    let path = request.uri().path();
    let any = FOR_ALL.contains(&path) || (sites.len() == 1 && path != READY);
    let its = sites
        .iter()
        .find(|(at, _)| at.eq_ignore_ascii_case(asked))
        .or_else(|| sites.first().filter(|_| any));
    its.map(|(_, site)| site)
}

/// "https://courts.example" is at "courts.example".
pub(crate) fn host(address: &str) -> &str {
    address.split_once("://").map_or(address, |(_, host)| host)
}
