//! Wrong sign-ins with an email that nobody here has. They have to behave like those of the staff, or the lock would tell
//! who works here: both are counted in the database, the fifth locks both for 15 minutes, and both begin anew as often.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::{LOCKED_FOR, WRONG_PASSWORDS};
use sqlx::PgExecutor;

use super::sign_in::{TRIES_LAST, locked};
use crate::{App, Problem, auth};

/// `take_try` for an email that nobody has. The email itself is not written down.
pub async fn take_try(app: &App, email: &str, now: Timestamp) -> Result<i16, Problem> {
    let who = auth::sign_of(app, &format!("email {email}"));
    // Nobody outside can work out whom a made-up email follows, because the sign is made with SECRET_KEY.
    let follows = who
        .iter()
        .take(7)
        .fold(0_i64, |n, b| n << 8 | i64::from(*b));
    // Behind a lock nothing may be written, as with the staff, or the time that the disk needs would tell them apart. The
    // conflict below would lock the row for that.
    sqlx::query_scalar!(
        "insert into unknown_sign_in as u (who, tries, last_at, follows)
         select $1::bytea, 1, $2::timestamptz, $3::bigint
         where not exists (select from unknown_sign_in where who = $1 and tries >= $4 and last_at > $5)
         on conflict (who) do update set last_at = $2,
           tries = case when u.tries >= $4 or u.last_at <= $6 then 1 else u.tries + 1 end
         where u.tries < $4 or u.last_at <= $5 returning u.tries",
        who,
        now.to_sqlx(),
        follows,
        WRONG_PASSWORDS,
        (now - LOCKED_FOR).to_sqlx(),
        (now - TRIES_LAST).to_sqlx(),
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(locked)
}

/// The count of one person who works here begins anew. The same has to happen to unknown emails now and then, or only
/// those of people who work here would ever do it. So each unknown email follows one person. After a sign-in a lock
/// stays, because behind one nobody could have signed in. A new password by link ends also that: `and_locks`.
pub async fn follow(db: impl PgExecutor<'_>, staff: i32, and_locks: bool) -> sqlx::Result<()> {
    sqlx::query!(
        "delete from unknown_sign_in u using (
           select count(*) filter (where id < $1) as place, greatest(count(*), 1) as people from staff
           where email_key is not null) s
         where u.follows % s.people = s.place and (u.tries < $2 or $3)",
        staff,
        WRONG_PASSWORDS,
        and_locks,
    )
    .execute(db)
    .await?;
    Ok(())
}
