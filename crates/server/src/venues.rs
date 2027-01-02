//! Many venues in one installation. Each has a database of its own with the same tables, and an address of its own. The
//! first is the one in DATABASE_URL and PUBLIC_URL; its table `other_venue` lists the others.
//!
//! An `App` belongs to one venue, and so does everything that takes one: pages, sessions, jobs, emails, copies. Only what
//! stands for the whole installation looks at `App::all`: signals to the watcher, counters, delivery reports.

#[cfg(test)]
pub(crate) mod tests;

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection};
use tower::ServiceExt;

use crate::config::Settings;
use crate::people::access;
use crate::{App, website};

/// What the host, the counters and Resend call. They know the installation and not a venue, so any address will do.
const FOR_ALL: [&str; 3] = ["/healthz", "/metrics", "/hooks/resend"];
/// Each venue has a monitor that asks for this. It has to notice when its venue is not served any more, so here no venue
/// answers for another, not even an only one.
const READY: &str = "/readyz";

/// So long the start waits for the database of one of the others.
const PATIENCE: Duration = Duration::from_secs(10);

type Failed = Box<dyn Error>;

/// Every venue of this installation, ready to work, the first one first.
pub async fn open(settings: Settings) -> Result<Vec<App>, Failed> {
    // PostgreSQL plans for a disk with a moving arm unless it is told otherwise, and then reads whole tables where an
    // index is faster.
    let login: PgConnectOptions = settings.database_url.parse()?;
    let login = login.options([("random_page_cost", "1.1")]);
    // After both have restarted, PostgreSQL may need longer than the app. A pool waits for it, a single connection not.
    let first = PgPoolOptions::new().max_connections(1);
    let first = first.connect_with(login.clone()).await?;
    let others = sqlx::query!("select database, address from other_venue order by database")
        .fetch_all(&first)
        .await?;
    first.close().await;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let most = connections(1 + others.len());
    let app = |login: PgConnectOptions, settings: Settings| {
        let pool = PgPoolOptions::new().max_connections(most);
        App::new(pool.connect_lazy_with(login), settings, http.clone())
    };
    let mut apps = vec![app(login.clone(), settings.clone())];
    for other in others {
        let settings = Settings {
            public_url: other.address,
            ..settings.clone()
        };
        let login = login.clone().database(&other.database);
        apps.push(App {
            name: other.database.into(),
            clock: apps[0].clock.clone(),
            ..app(login, settings)
        });
    }
    access::check_settings(&apps[0]).await?;
    for app in &apps[1..] {
        // Trouble at one venue must not keep the others closed. Its own pages and jobs go on saying that it is broken.
        let checked = tokio::time::timeout(PATIENCE, access::check_settings(app)).await;
        if !matches!(checked, Ok(Ok(()))) {
            tracing::error!(
                venue = &*app.name,
                "SECRET_KEY does not fit this venue, or its database is away"
            );
        }
    }
    Ok(together(apps))
}

/// How many connections each venue may use at once, so that a busy one leaves enough for the others. PostgreSQL takes
/// 100, and during an update two copies of the app run side by side.
/// ponytail: up to 5 venues that always fits, up to 10 outside an update. For more, raise max_connections in PostgreSQL.
fn connections(venues: usize) -> u32 {
    u32::try_from(40 / venues).unwrap_or(0).clamp(8, 20)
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
pub fn websites(apps: &[App]) -> Router {
    let site = |app: &App| {
        let at = host(&app.settings.public_url).to_owned();
        (at, website(app.clone()))
    };
    let sites: Arc<[(String, Router)]> = apps.iter().map(site).collect();
    Router::new().fallback(move |request: Request| {
        let site = find(&sites, &request).cloned();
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

/// Adds a venue at this address, with a database of its own, and gives the name of that database. Done again it finishes
/// what was cut off, and changes nothing that is there.
pub async fn add(owner_url: &str, first: &str, address: &str) -> Result<String, Failed> {
    let origin = reqwest::Url::parse(address).map(|url| url.origin().ascii_serialization());
    if origin.as_deref().ok() != Some(address) {
        return Err(
            "The address has to look like https://courts.example, without a slash at the end"
                .into(),
        );
    }
    if host(address).eq_ignore_ascii_case(host(first)) {
        return Err("This is the address of the first venue.".into());
    }
    if first.starts_with("https:") && !address.starts_with("https:") {
        return Err("The address has to begin with https://".into());
    }
    let name = host(address).replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let mut home = PgConnection::connect(owner_url).await?;
    let mut list = home.begin().await?;
    let new = sqlx::query!(
        "insert into other_venue (database, address) values ($1, $2) on conflict (address) do nothing",
        format!("venue_{name}"),
        address
    )
    .execute(&mut *list)
    .await
    .map_err(|_| "This address is too long, or too much like the one of another venue.")?;
    let database = sqlx::query_scalar!(
        "select database from other_venue where address = $1",
        address
    )
    .fetch_one(&mut *list)
    .await?;
    let there = is_there(&mut list, &database).await?;
    if there && new.rows_affected() == 1 {
        // The line goes away with the transaction.
        return Err(format!("There is a database {database} already, with the data of a venue that has left. docs/RUNBOOK.md, part 11 D, says when it may go.").into());
    }
    list.commit().await?;
    if !there {
        // A name cannot be a parameter. The list takes only small letters, digits and _.
        let make = format!("create database {database}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(make))
            .execute(&mut home)
            .await?;
    }
    up_to_date(owner_url, &database).await?;
    Ok(database)
}

/// Brings the tables of every venue up to date, the first one first. Trouble at one of the others does not stop the
/// rest; the answer says what it was. A database that is missing is named and not made: an empty one in its place would
/// look like a venue that has just begun, and its copies would take the place of the good ones.
pub async fn migrate(owner_url: &str) -> Result<Vec<String>, Failed> {
    let mut home = PgConnection::connect(owner_url).await?;
    change_tables(&mut home).await?;
    let others = sqlx::query_scalar!("select database from other_venue order by database")
        .fetch_all(&mut home)
        .await?;
    let mut trouble = Vec::new();
    for database in others {
        if !is_there(&mut home, &database).await? {
            println!(
                "{database} IS MISSING. Its venue stays closed until you restore it: docs/RUNBOOK.md, part 11 C."
            );
        } else if let Err(e) = up_to_date(owner_url, &database).await {
            trouble.push(format!("{database}: {e}"));
        }
    }
    Ok(trouble)
}

async fn is_there(home: &mut PgConnection, database: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"select exists (select from pg_database where datname = $1) as "there!""#,
        database
    )
    .fetch_one(home)
    .await
}

async fn up_to_date(owner_url: &str, database: &str) -> Result<(), Failed> {
    let login: PgConnectOptions = owner_url.parse()?;
    let mut db = PgConnection::connect_with(&login.database(database)).await?;
    change_tables(&mut db).await
}

async fn change_tables(db: &mut PgConnection) -> Result<(), Failed> {
    let mut changes = sqlx::migrate!("../../migrations");
    // An update is undone by starting the version before. That one must accept a table change it does not know yet.
    changes.set_ignore_missing(true).run(db).await?;
    Ok(())
}
