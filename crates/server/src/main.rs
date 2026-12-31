use std::error::Error;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use clap::{Parser, Subcommand};
use hmac::{Hmac, KeyInit, Mac};
use server::config::Settings;
use server::copies::{check, restored};
use server::people::access;
use server::{App, observe, website, worker};
use sha2::{Digest, Sha256};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::sync::watch;

/// Court booking for one pickleball venue.
#[derive(Parser)]
#[command(version)]
struct Cli {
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
    /// Brings the tables up to date and gives the app's own login its password. Runs before each new version starts.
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
    match Cli::parse().what {
        What::Serve(settings) => serve(*settings).await,
        What::Owner {
            name,
            email,
            settings,
        } => owner(*settings, &name, &email).await,
        What::Migrate {
            database_owner_url,
            database_url,
        } => migrate(&database_owner_url, &database_url).await,
        What::AfterRestore { seen, settings } => {
            let app = app(*settings).await?;
            let done = restored::after_restore(&app, &seen).await;
            println!("{}", done.map_err(|problem| problem.message)?);
            Ok(())
        }
        What::Check {
            what,
            out,
            settings,
        } => compare(what, out, *settings).await,
    }
}

async fn compare(
    what: check::What,
    out: Option<PathBuf>,
    settings: Settings,
) -> Result<(), Box<dyn Error>> {
    let app = app(settings).await?;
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

/// The app with its connections, ready to work.
async fn app(settings: Settings) -> Result<App, Box<dyn Error>> {
    observe::logs::start();
    // PostgreSQL plans for a disk with a moving arm unless it is told otherwise, and then reads whole tables where an
    // index is faster.
    let login: PgConnectOptions = settings.database_url.parse()?;
    let login = login.options([("random_page_cost", "1.1")]);
    let db = PgPoolOptions::new()
        .max_connections(20)
        .connect_with(login)
        .await?;
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let app = App::new(db, settings, http);
    access::check_settings(&app).await?;
    Ok(app)
}

async fn owner(settings: Settings, name: &str, email: &str) -> Result<(), Box<dyn Error>> {
    let app = app(settings).await?;
    let link = access::first_owner(&app, name, email).await;
    let link = link.map_err(|problem| {
        let fields: Vec<String> = problem.fields.into_values().collect();
        format!("{} {}", problem.message, fields.join(" "))
    })?;
    println!("Open this link within 3 days and set a password. It is shown only now:\n{link}");
    Ok(())
}

async fn serve(settings: Settings) -> Result<(), Box<dyn Error>> {
    let app = app(settings).await?;
    let port = app.settings.port;
    let (stop, stopped) = watch::channel(false);
    let jobs = worker::start(&app, &stopped);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, "ready");
    axum::serve(listener, website(app))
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
    let mut db = <sqlx::PgConnection as sqlx::Connection>::connect(owner_url).await?;
    let mut changes = sqlx::migrate!("../../migrations");
    // An update is undone by starting the version before. That one must accept a table change it does not know yet.
    changes.set_ignore_missing(true).run(&mut db).await?;
    let url = reqwest::Url::parse(app_url)?;
    let password = url
        .password()
        .filter(|p| p.len() >= 16 && p.chars().all(|c| c.is_ascii_alphanumeric()));
    let password =
        password.ok_or("DATABASE_URL needs a password of at least 16 letters and digits")?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(set_password(password)))
        .execute(&mut db)
        .await?;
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
