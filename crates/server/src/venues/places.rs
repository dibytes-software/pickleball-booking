//! The tables of every venue, and the databases that wait for venues to come. All of it needs the login that owns the
//! tables, which only the command `migrate` has. So whoever takes over the running app can hand out an empty place, and
//! can neither make a database nor change a table.

use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, PgConnection};

use super::{Failed, connections, room};

/// So many empty databases are kept ready at most. Each deploy makes new ones for those that were given to a venue.
const READY: i64 = 9;

/// Brings the tables of every venue up to date, the first one first, and keeps places ready until there is room for
/// `places` venues in all, or for as many as PostgreSQL has connections for. Trouble at one does not stop the rest; the answer says what it was at a venue. An empty place
/// that makes trouble is only not given away, because no venue needs it yet. The database of a venue
/// that is missing is named and not made: an empty one in its place would look like a venue that has just begun, and its
/// copies would take the place of the good ones.
pub async fn migrate(owner_url: &str, places: Option<u16>) -> Result<Vec<String>, Failed> {
    let mut home = PgConnection::connect(owner_url).await?;
    change_tables(&mut home).await?;
    let places = match places {
        Some(places) => i64::from(places),
        None => room(connections(&mut home).await?),
    };
    plan(&mut home, places).await?;
    // One question for both lists: meanwhile the version that still runs may hand out a place.
    let all = sqlx::query!(
        r#"select database as "database!", place as "place!" from (
             select database, false as place from other_venue union all select database, true from venue_place
           ) as both_lists order by place, database"#
    )
    .fetch_all(&mut home)
    .await?;
    let mut trouble = Vec::new();
    for line in all {
        let database = line.database;
        let done = if line.place {
            make_ready(&mut home, owner_url, &database).await
        } else if is_there(&mut home, &database).await? {
            up_to_date(owner_url, &database).await.map(|_| ())
        } else {
            println!(
                "{database} IS MISSING. Its venue stays closed until you restore it: docs/RUNBOOK.md, part 11 C."
            );
            Ok(())
        };
        match done {
            Ok(()) => {}
            Err(e) if line.place => {
                println!("{database} is not ready for a venue: {e}");
                let kept = sqlx::query!(
                    "update venue_place set ready = false where database = $1",
                    database
                )
                .execute(&mut home)
                .await?;
                if kept.rows_affected() == 0 {
                    trouble.push(format!("{database}, just given to a venue: {e}"));
                }
            }
            Err(e) => trouble.push(format!("{database}: {e}")),
        }
    }
    Ok(trouble)
}

/// Writes down which places there shall be. The line comes before the database, so that a run that is cut off is finished
/// by the next one. Names are made up and never come back: the copies of a venue that has left are kept under its name.
/// A place that was ready and has no database any more stands in a list from a copy. Since then it may have been given to
/// a venue, whose copies lie under that name too.
pub(super) async fn plan(home: &mut PgConnection, places: i64) -> sqlx::Result<()> {
    let gone = sqlx::query_scalar!(
        "delete from venue_place p
         where p.ready and not exists (select from pg_database where datname = p.database) returning p.database"
    );
    for database in gone.fetch_all(&mut *home).await? {
        println!(
            "{database} is gone and is not given to anybody. Was a venue there? docs/RUNBOOK.md, part 5."
        );
    }
    sqlx::query!(
        "insert into venue_place (database)
         select 'venue_' || left(replace(gen_random_uuid()::text, '-', ''), 10) from generate_series(
           1, least($1::bigint - 1 - (select count(*) from other_venue), $2) - (select count(*) from venue_place))",
        places,
        READY
    )
    .execute(home)
    .await?;
    Ok(())
}

/// The lists can be older than the databases, after a restore of the first venue. A place where somebody works already
/// must never be handed out again, so it leaves the list.
async fn make_ready(
    home: &mut PgConnection,
    owner_url: &str,
    database: &str,
) -> Result<(), Failed> {
    if !is_there(home, database).await? {
        // A name cannot be a parameter. The list takes only small letters, digits and _.
        let make = format!("create database {database}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(make))
            .execute(&mut *home)
            .await?;
    }
    let mut its = up_to_date(owner_url, database).await?;
    let used = sqlx::query_scalar!(r#"select exists (select from activity_log) as "used!""#)
        .fetch_one(&mut its)
        .await?;
    if !used {
        sqlx::query!(
            "update venue_place set ready = true where database = $1",
            database
        )
        .execute(home)
        .await?;
        return Ok(());
    }
    let listed = sqlx::query!("delete from venue_place where database = $1", database)
        .execute(home)
        .await?;
    if listed.rows_affected() == 1 {
        println!(
            "{database} HOLDS A VENUE that is on no list. It stays closed until you put it back: docs/RUNBOOK.md, part 11 C."
        );
    }
    Ok(())
}

async fn is_there(home: &mut PgConnection, database: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"select exists (select from pg_database where datname = $1) as "there!""#,
        database
    )
    .fetch_one(home)
    .await
}

async fn up_to_date(owner_url: &str, database: &str) -> Result<PgConnection, Failed> {
    let login: PgConnectOptions = owner_url.parse()?;
    let mut db = PgConnection::connect_with(&login.database(database)).await?;
    change_tables(&mut db).await?;
    Ok(db)
}

async fn change_tables(db: &mut PgConnection) -> Result<(), Failed> {
    let mut changes = sqlx::migrate!("../../migrations");
    // An update is undone by starting the version before. That one must accept a table change it does not know yet.
    changes.set_ignore_missing(true).run(db).await?;
    Ok(())
}
