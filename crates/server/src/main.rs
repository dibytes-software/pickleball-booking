use std::error::Error;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use clap::{Parser, Subcommand};
use hmac::{Hmac, KeyInit, Mac};
use server::config::Settings;
use server::copies::{check, restored};
use server::people::access;
use server::{App, observe, venues, worker};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

/// Court booking for pickleball venues.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// For owner, after-restore and check: the address of another venue than the first.
    #[arg(long, global = true)]
    venue: Option<String>,
    #[command(subcommand)]
    what: What,
}

#[derive(Subcommand)]
enum What {
    /// Runs the website and the work in the background.
    Serve(Box<Settings>),
    /// Makes the first owner of an empty system and prints the invitation link, once.
    Owner {
        #[arg(long)]
        name: String,
        #[arg(long)]
        email: String,
        #[command(flatten)]
        settings: Box<Settings>,
    },
    /// Adds a venue at an address of its own and makes its first owner. Prints the invitation link, once.
    AddVenue {
        /// As people type it: https://courts.example
        #[arg(long)]
        address: String,
        /// The name of its owner.
        #[arg(long)]
        name: String,
        #[arg(long)]
        email: String,
        /// The login that owns the tables. It makes the database of the new venue.
        #[arg(long, env, hide_env_values = true)]
        database_owner_url: String,
        #[command(flatten)]
        settings: Box<Settings>,
    },
    /// Brings the tables of every venue up to date and gives the app's own login its password. Runs before each new version starts.
    Migrate {
        /// The login that owns the tables. Only this command uses it.
        #[arg(long, env, hide_env_values = true)]
        database_owner_url: String,
        /// The app's own login. Its password is taken from here.
        #[arg(long, env, hide_env_values = true)]
        database_url: String,
    },
    /// After a restore: goes on behind the numbers that people have seen already, and can send sales back to paper.
    AfterRestore {
        #[command(flatten)]
        seen: restored::Seen,
        #[command(flatten)]
        settings: Box<Settings>,
    },
    /// Compares what the app makes with the database: the copies outside, the emails, the invoice files.
    /// Ends with an error when something is missing, extra, different or late.
    Check {
        what: check::What,
        /// Writes both sides as tables into this folder: source.tsv and copy.tsv.
        #[arg(long)]
        out: Option<PathBuf>,
        #[command(flatten)]
        settings: Box<Settings>,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let Cli { venue, what } = Cli::parse();
    match what {
        What::Serve(settings) => serve(*settings).await,
        What::Owner {
            name,
            email,
            settings,
        } => owner(*settings, venue, &name, &email).await,
        What::AddVenue {
            address,
            name,
            email,
            database_owner_url,
            settings,
        } => {
            venues::add(&database_owner_url, &settings.public_url, &address).await?;
            owner(*settings, Some(address), &name, &email).await?;
            println!("Start the app again, and point the address at it: docs/RUNBOOK.md, part 11.");
            Ok(())
        }
        What::Migrate {
            database_owner_url,
            database_url,
        } => migrate(&database_owner_url, &database_url).await,
        What::AfterRestore { seen, settings } => {
            let chosen = venue.is_some();
            let app = app(*settings, venue).await?;
            let at = |app: &App| app.settings.public_url.clone();
            if !chosen && app.all().len() > 1 {
                // Skipped numbers cannot be taken back, so nobody is guessed here.
                let all: Vec<String> = app.all().iter().map(at).collect();
                return Err(
                    format!("Which venue? Add --venue and one of: {}", all.join(" ")).into(),
                );
            }
            let done = restored::after_restore(&app, &seen).await;
            println!("{}\n{}", at(&app), done.map_err(|problem| problem.message)?);
            Ok(())
        }
        What::Check {
            what,
            out,
            settings,
        } => compare(what, out, app(*settings, venue).await?).await,
    }
}

async fn compare(what: check::What, out: Option<PathBuf>, app: App) -> Result<(), Box<dyn Error>> {
    let compared = check::compare(&app, what).await.map_err(|p| p.message)?;
    if let Some(folder) = out {
        compared.write_to(&folder)?;
    }
    let (wrong, late) = (compared.wrong(), if compared.late { ", late" } else { "" });
    println!(
        "{}: {} compared, {} wrong{late}",
        check::name(what),
        compared.here.len(),
        wrong.len()
    );
    for name in &wrong {
        println!("  {name}");
    }
    if compared.is_right() {
        Ok(())
    } else {
        Err("not the same".into())
    }
}

/// The venue at this address, or the first one, with its connections, ready to work.
async fn app(settings: Settings, address: Option<String>) -> Result<App, Box<dyn Error>> {
    observe::logs::start();
    let address = address.unwrap_or_else(|| settings.public_url.clone());
    let mut all = venues::open(settings).await?.into_iter();
    let app = all.find(|app| app.settings.public_url == address);
    app.ok_or_else(|| format!("There is no venue at {address}.").into())
}

async fn owner(
    settings: Settings,
    venue: Option<String>,
    name: &str,
    email: &str,
) -> Result<(), Box<dyn Error>> {
    let app = app(settings, venue).await?;
    let link = access::first_owner(&app, name, email).await;
    let link = link.map_err(|problem| {
        let fields: Vec<String> = problem.fields.into_values().collect();
        format!("{} {}", problem.message, fields.join(" "))
    })?;
    println!("Open this link within 3 days and set a password. It is shown only now:\n{link}");
    Ok(())
}

async fn serve(settings: Settings) -> Result<(), Box<dyn Error>> {
    observe::logs::start();
    let port = settings.port;
    let apps = venues::open(settings).await?;
    let (stop, stopped) = watch::channel(false);
    let jobs = worker::start(&apps, &stopped);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, venues = apps.len(), "ready");
    axum::serve(listener, venues::websites(&apps))
        .with_graceful_shutdown(asked_to_stop())
        .await?;
    stop.send_replace(true);
    jobs.join_all().await;
    tracing::info!("stopped");
    Ok(())
}

/// Ctrl-C, or SIGTERM from the host.
async fn asked_to_stop() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("a signal handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

async fn migrate(owner_url: &str, app_url: &str) -> Result<(), Box<dyn Error>> {
    let trouble = venues::migrate(owner_url).await?;
    let mut db = <sqlx::PgConnection as sqlx::Connection>::connect(owner_url).await?;
    let url = reqwest::Url::parse(app_url)?;
    let password = url
        .password()
        .filter(|p| p.len() >= 16 && p.chars().all(|c| c.is_ascii_alphanumeric()));
    let password =
        password.ok_or("DATABASE_URL needs a password of at least 16 letters and digits")?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(set_password(password)))
        .execute(&mut db)
        .await?;
    if !trouble.is_empty() {
        return Err(trouble.join("\n").into());
    }
    println!("The tables are up to date.");
    Ok(())
}

/// PostgreSQL keeps only a proof of the password. Made here, because the password in a statement could land in the log
/// of the database server.
fn set_password(password: &str) -> String {
    // Safe between the quotes: nothing in it can end them.
    let proof = scram(password, &rand::random::<[u8; 16]>());
    format!("alter role booking_app login password '{proof}'")
}

/// SCRAM-SHA-256 as PostgreSQL stores it (RFC 5802, RFC 5803). For letters and digits: others would have to be brought
/// into one form first.
fn scram(password: &str, salt: &[u8]) -> String {
    let salted: [u8; 32] = pbkdf2::pbkdf2_hmac_array::<Sha256, 32>(password.as_bytes(), salt, 4096);
    let key = |name: &[u8]| {
        let mac = Hmac::<Sha256>::new_from_slice(&salted).expect("any length is a key");
        mac.chain_update(name).finalize().into_bytes()
    };
    let (salt, stored) = (STANDARD.encode(salt), Sha256::digest(key(b"Client Key")));
    let (stored, server) = (STANDARD.encode(stored), STANDARD.encode(key(b"Server Key")));
    format!("SCRAM-SHA-256$4096:{salt}${stored}:{server}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What PostgreSQL makes of the same password with the same salt is the measure.
    #[sqlx::test(migrations = "../../migrations")]
    async fn threat_leak_in_logs_the_database_server_gets_no_password_in_clear_text(
        db: sqlx::PgPool,
    ) {
        let password = "madeupmadeupmadeup";
        assert!(!set_password(password).contains(password));
        // A login belongs to the whole server. This one has its own name and goes with the transaction.
        let mut tx = db.begin().await.expect("begin");
        sqlx::query("create role made_up_login password 'madeupmadeupmadeup'")
            .execute(&mut *tx)
            .await
            .expect("role");
        let theirs: String =
            sqlx::query_scalar("select rolpassword from pg_authid where rolname = 'made_up_login'")
                .fetch_one(&mut *tx)
                .await
                .expect("proof");
        let salt = theirs.split([':', '$']).nth(2).expect("salt");
        let salt = STANDARD.decode(salt).expect("base64");
        assert_eq!(scram(password, &salt), theirs);
    }
}
