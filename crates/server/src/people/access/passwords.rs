//! Passwords: kept as Argon2id hashes, at least 12 characters, none of the common ones (FR-54, NFR-17).

use std::time::Duration;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::http::StatusCode;
use rules::input;
use sqlx::PgConnection;
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::timeout;

use crate::Problem;

/// Source and licence stand at the top of the file.
const COMMON: &str = include_str!("common_passwords.txt");

/// Checked when there is no password to compare with, so that an unknown email takes the same time as a known one.
const NOBODY: &str = "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// Each hash takes 19 MB of memory and a processor for some milliseconds. The others wait for their turn.
static TURNS: Semaphore = Semaphore::const_new(4);
const PATIENCE: Duration = Duration::from_secs(5);

/// Given back when it is dropped.
pub type Turn = SemaphorePermit<'static>;

/// Whoever counts a try takes the turn first. Otherwise a flood of strangers could make right passwords count as
/// wrong ones, because nobody got to look at them.
pub async fn turn() -> Result<Turn, Problem> {
    match timeout(PATIENCE, TURNS.acquire()).await {
        Ok(Ok(turn)) => Ok(turn),
        _ => {
            let message = "Many people are signing in. Please try again in a minute.";
            Err(Problem::new(
                StatusCode::TOO_MANY_REQUESTS,
                "too_many",
                message,
            ))
        }
    }
}

async fn heavy<T: Send + 'static>(
    turn: Turn,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Problem> {
    let done = tokio::task::spawn_blocking(move || {
        // Given back when the work is done, also when nobody waits for the answer any more.
        let _turn = turn;
        work()
    });
    done.await.map_err(|_| Problem::broken("password hash"))
}

/// `hash` is None for a person without a password and for an email that nobody has.
pub async fn matches(turn: Turn, typed: &str, hash: Option<&str>) -> Result<bool, Problem> {
    let (typed, hash) = (typed.to_owned(), hash.map(str::to_owned));
    heavy(turn, move || {
        let compare_with = hash.as_deref().unwrap_or(NOBODY);
        let same = Argon2::default().verify_password(typed.as_bytes(), compare_with);
        same.is_ok() && hash.is_some()
    })
    .await
}

/// The default of the package is what OWASP names: Argon2id with 19 MiB, 2 rounds, 1 lane.
pub async fn new_hash(typed: &str) -> Result<String, Problem> {
    let typed = typed.to_owned();
    let work = move || Argon2::default().hash_password(typed.as_bytes()).ok();
    let hash: Option<PasswordHash> = heavy(turn().await?, work).await?;
    let hash = hash.ok_or_else(|| Problem::broken("password hash"))?;
    Ok(hash.to_string())
}

/// What is wrong with a new password, as a sentence for the field.
pub async fn flaw(
    db: &mut PgConnection,
    typed: &str,
    name: &str,
    email: &str,
) -> Result<Option<&'static str>, Problem> {
    if let Err(fix) = input::password(typed) {
        return Ok(Some(fix));
    }
    let venue = sqlx::query!("select trade_name, registered_name from venue")
        .fetch_optional(db)
        .await?;
    let mut names = vec![name.to_owned(), email.to_owned()];
    names.extend(
        venue
            .into_iter()
            .flat_map(|v| [v.trade_name, v.registered_name]),
    );
    let easy = too_easy(typed, &names);
    Ok(easy.then_some("Many people use this password, or it is a name. Choose another one"))
}

/// A name counts whatever digits and signs stand around it: "Test Courts 2027".
fn too_easy(typed: &str, names: &[String]) -> bool {
    let letters = |text: &str| -> String {
        let small = text.to_lowercase();
        small.chars().filter(|sign| sign.is_alphabetic()).collect()
    };
    let (small, bare) = (typed.to_lowercase(), letters(typed));
    COMMON.lines().any(|common| common == small)
        || names
            .iter()
            .any(|name| !bare.is_empty() && letters(name) == bare)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threat_guess_password_common_ones_and_names_are_refused() {
        let is_about = |line: &&str| *line == "#" || line.starts_with("# ");
        let common: Vec<&str> = COMMON.lines().filter(|line| !is_about(line)).collect();
        assert_eq!(common.len(), 3000);
        for password in common {
            assert!(password.chars().count() >= 12, "{password}");
            assert!(too_easy(password, &[]), "{password}");
            assert!(too_easy(&password.to_uppercase(), &[]), "{password}");
        }
        let names = ["Test Courts", "Ben Santos", "ben@example.com"].map(str::to_owned);
        for password in [
            "testcourts2027",
            "Test Courts!!",
            "2027 ben santos",
            "ben@example.com",
        ] {
            assert!(too_easy(password, &names), "{password}");
        }
        for password in ["seven wet paddles", "testcourts are green", "984213570618"] {
            assert!(!too_easy(password, &names), "{password}");
        }
    }

    #[tokio::test]
    async fn nfr_17_passwords_are_stored_as_argon2id() {
        let hash = new_hash("seven wet paddles").await.expect("hash");
        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{hash}"
        );
        let again = new_hash("seven wet paddles").await.expect("hash");
        assert_ne!(hash, again);
        for (typed, against, same) in [
            ("seven wet paddles", Some(&hash), true),
            ("seven wet paddle", Some(&hash), false),
            ("seven wet paddles", None, false),
        ] {
            let turn = turn().await.expect("a turn");
            let answer = matches(turn, typed, against.map(String::as_str)).await;
            assert_eq!(answer.expect("compared"), same);
        }
        // The stand-in is a hash like the others. A broken one would be refused at once, and taking no time tells
        // that nobody has this email.
        let stand_in = PasswordHash::new(NOBODY).expect("a hash");
        let real = PasswordHash::new(&hash).expect("a hash");
        assert_eq!(stand_in.params, real.params);
    }
}
