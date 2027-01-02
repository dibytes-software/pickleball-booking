//! Two venues in one installation. Both have the same courts, people, numbers of rows and prices, so a mix-up shows.

use axum::body::Body;
use axum::http::Method;
use axum::response::Response;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool};
use uuid::Uuid;

use super::page::whole;
use super::*;
use crate::activity::{self, By, Entry};
use crate::auth;
use crate::testkit::{As, Kit, manila};

fn owner_url(kit: &Kit) -> String {
    kit.admin.connect_options().to_url_lossy().to_string()
}

/// An address that no other test has: all of them share one PostgreSQL.
fn new_address() -> String {
    format!("https://{}.example", Uuid::new_v4().simple())
}

/// Makes one place ready, as `migrate` does in front of each new version.
async fn place(kit: &Kit) -> String {
    let name = format!("venue_{}", Uuid::new_v4().simple());
    sqlx::query("insert into venue_place (database) values ($1)")
        .bind(&name)
        .execute(&kit.admin)
        .await
        .expect("a line");
    assert_eq!(
        migrate(&owner_url(kit), Some(1)).await.expect("tables"),
        [""; 0]
    );
    name
}

/// The websites of these venues, which stay as they are.
fn websites(apps: &[App]) -> Router {
    served(watch::channel(sites(apps)).1)
}

/// The test venue twice, each in a database of its own. They do not know of each other yet: that takes `Two::of`.
pub(crate) async fn twins(db: PgPool) -> (Kit, Kit) {
    let first = Kit::venue(db).await;
    let address = new_address();
    place(&first).await;
    let name: String = sqlx::query_scalar("select open_venue($1)")
        .bind(&address)
        .fetch_one(&first.app.db)
        .await
        .expect("added");
    let login = first.admin.connect_options().as_ref().clone();
    let its = PgPool::connect_with(login.database(&name)).await;
    let second = Kit::venue(its.expect("its database")).await.with(|app| {
        app.name = name.into();
        Arc::make_mut(&mut app.settings).public_url = address;
    });
    (first, second)
}

/// Both in one installation, as `open` makes it.
pub(crate) struct Two {
    pub first: Kit,
    pub second: Kit,
    web: Router,
}

impl Two {
    pub fn of(first: Kit, second: Kit) -> Self {
        let apps = together(vec![first.app.clone(), second.app.clone()]);
        Self {
            web: websites(&apps),
            first: first.with(|app| *app = apps[0].clone()),
            second: second.with(|app| *app = apps[1].clone()),
        }
    }

    /// What a browser with the session or the link of `who` gets at the address of `at`.
    pub async fn ask(
        &self,
        at: &Kit,
        method: Method,
        path: &str,
        who: &As,
        body: Value,
    ) -> Response {
        let request = at
            .request(method, path, who, Uuid::now_v7())
            .header(header::HOST, host(&at.app.settings.public_url))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()));
        self.send(request.expect("request")).await
    }

    async fn send(&self, request: Request) -> Response {
        self.web.clone().oneshot(request).await.expect("answer")
    }
}

async fn read(answer: Response) -> (StatusCode, Value) {
    let status = answer.status();
    let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
    let body = serde_json::from_slice(&body.expect("body")).unwrap_or_default();
    (status, body)
}

/// Court 1 at 7 PM is sold once at each venue, and each sale is invoice number 1 of its own seller.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_63_each_venue_has_its_own_hours_numbers_and_log(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    let form = json!({
        "court_id": 1, "hours": [manila("2027-03-03 19:00")], "name": "Leo", "method": "cash",
    });
    for kit in [&two.first, &two.second] {
        kit.at("2027-03-03 18:00");
        kit.permit(0).await;
        let ben = kit.sign_in("Ben").await;
        let sell = || two.ask(kit, Method::POST, "/api/staff/walk-ins", &ben, form.clone());
        let (status, sold) = read(sell().await).await;
        assert_eq!(status, StatusCode::OK, "{sold}");
        assert_eq!(sold["booking"]["documents"][0]["number"], 1, "{sold}");
        assert_eq!(read(sell().await).await.0, StatusCode::CONFLICT);
        for (count, rows) in [
            ("select count(*) from booking", 1),
            (
                "select count(*) from activity_log where action like 'booking%' or action like 'walk%'",
                1,
            ),
            ("select count(*) from activity_log_broken", 0),
        ] {
            assert_eq!(kit.count(count).await, rows, "{count}");
        }
    }
}

/// A price, a name and a switched-off account at one venue leave the other as it was.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_63_what_one_owner_sets_counts_only_there(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    sqlx::raw_sql(
        "update venue set trade_name = 'North Courts'; update price set amount = 999;
         update staff set switched_off_at = '2027-03-01T00:00:00Z' where name = 'Ben'",
    )
    .execute(&two.first.admin)
    .await
    .expect("changed");
    for (kit, name) in [(&two.first, "North Courts"), (&two.second, "Test Courts")] {
        let (_, about) = read(
            two.ask(kit, Method::GET, "/api/venue", &As::Player, Value::Null)
                .await,
        )
        .await;
        assert!(about.to_string().contains(name), "{name}: {about}");
        let ben = kit.sign_in("Ben").await;
        let me = two
            .ask(kit, Method::GET, "/api/staff/me", &ben, Value::Null)
            .await;
        assert_eq!(me.status() == StatusCode::OK, name == "Test Courts");
    }
}

/// The guard of the addresses does not look at this link, the handler does.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_staff_link_opens_only_its_own_venue(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    let token = auth::as_text(&auth::new_secret());
    sqlx::query(
        "insert into staff_link (token_hash, staff_id, purpose, made_at, ends_at) values ($1, 1, 'reset', $2, $3)",
    )
    .bind(auth::hash(&token))
    .bind(manila("2027-03-01 08:59").to_sqlx())
    .bind(manila("2027-03-01 09:59").to_sqlx())
    .execute(&two.first.admin)
    .await
    .expect("link");
    for (kit, opens) in [(&two.first, true), (&two.second, false)] {
        let request = kit
            .request(Method::GET, "/api/staff/link", &As::Player, Uuid::now_v7())
            .header(header::HOST, host(&kit.app.settings.public_url))
            .header(header::AUTHORIZATION, format!("Link {token}"))
            .body(Body::empty());
        let (status, body) = read(two.send(request.expect("request")).await).await;
        assert_eq!(status == StatusCode::OK, opens, "{status} {body}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_the_address_decides_which_venue_answers(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    let second = host(&two.second.app.settings.public_url).to_owned();
    let at = |host: &str, path: &str| {
        let mut request = Request::get(path);
        if !host.is_empty() {
            request = request.header(header::HOST, host);
        }
        two.send(request.body(Body::empty()).expect("request"))
    };
    let capitals = second.to_uppercase();
    for (host, path, status) in [
        ("courts.example", "/api/venue", 200),
        (&second, "/api/venue", 200),
        (&capitals, "/api/venue", 200),
        ("elsewhere.example", "/api/venue", 404),
        ("elsewhere.example", "/", 404),
        ("elsewhere.example", "/staff", 404),
        ("courts.example.elsewhere.example", "/api/venue", 404),
        ("", "/api/venue", 404),
        // The host asks without knowing a venue. The monitor of a venue asks for that one.
        ("elsewhere.example", "/healthz", 200),
        ("", "/healthz", 200),
        (&second, "/readyz", 200),
        ("elsewhere.example", "/readyz", 404),
    ] {
        assert_eq!(at(host, path).await.status(), status, "{host}{path}");
    }
    // A page of one venue cannot act at the other: each takes changes only from its own pages.
    let request = two
        .first
        .request(Method::POST, "/api/quote", &As::Player, Uuid::now_v7())
        .header(header::HOST, &second)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"));
    let (status, body) = read(two.send(request.expect("request")).await).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::FORBIDDEN, &json!("not_allowed"))
    );

    // As long as there is one venue, every address that leads here shows it, as before there could be others. But the
    // monitor of a venue that got lost has to say so.
    for (path, status) in [("/api/venue", 200), ("/readyz", 404)] {
        let alone = websites(std::slice::from_ref(&two.first.app));
        let request = Request::get(path).header(header::HOST, "elsewhere.example");
        let request = request.body(Body::empty()).expect("request");
        let answer = alone.oneshot(request).await.expect("answer");
        assert_eq!(answer.status(), status, "{path}");
    }
}

async fn in_database(kit: &Kit, database: &str) -> sqlx::Result<PgConnection> {
    let login = kit.admin.connect_options().as_ref().clone();
    PgConnection::connect_with(&login.database(database)).await
}

async fn run(kit: &Kit, sql: &'static str, database: &str) {
    sqlx::query(sql)
        .bind(database)
        .execute(&kit.admin)
        .await
        .expect(sql);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_64_every_venue_and_every_place_gets_every_table(db: PgPool) {
    let kit = Kit::venue(db).await;
    let owner = owner_url(&kit);
    // The first venue and two places. A second run finds all of it there.
    for _ in 0..2 {
        assert_eq!(migrate(&owner, Some(3)).await.expect("tables"), [""; 0]);
        let ready = "select count(*) from venue_place where ready";
        assert_eq!(kit.count(ready).await, 2);
    }
    let open = "select open_venue($1)";
    let mut names: Vec<String> = Vec::new();
    for _ in 0..2 {
        let name = sqlx::query_scalar(open).bind(new_address());
        names.push(name.fetch_one(&kit.app.db).await.expect("a place"));
    }
    let none = sqlx::query_scalar(open).bind(new_address());
    let none: Option<String> = none.fetch_one(&kit.app.db).await.expect("an answer");
    assert_eq!(none, None);
    assert_eq!(kit.count("select count(*) from venue_place").await, 0);
    assert_eq!(kit.count("select count(*) from other_venue").await, 2);
    for name in &names {
        let mut its = in_database(&kit, name).await.expect("its database");
        let changes = "select count(*) from _sqlx_migrations where success";
        let changes: i64 = sqlx::query_scalar(changes)
            .fetch_one(&mut its)
            .await
            .expect("changes");
        assert_eq!(changes, crate::MIGRATIONS.iter().count() as i64, "{name}");
        // Nobody works there and nothing is set, as on the first day of the first venue.
        let rows: i64 = sqlx::query_scalar("select count(*) from staff")
            .fetch_one(&mut its)
            .await
            .expect("staff");
        assert_eq!(rows, 0, "{name}");
    }

    // The database of one venue is away, and the tables of another cannot be changed. Nobody makes an empty one in place
    // of the first, and the places get their tables all the same.
    let away = format!("venue_{}", Uuid::new_v4().simple());
    let line = "insert into other_venue values ($1, 'https://away.example')";
    run(&kit, line, &away).await;
    let mut its = in_database(&kit, &names[0]).await.expect("its database");
    sqlx::query("update _sqlx_migrations set checksum = '' where version = 1")
        .execute(&mut its)
        .await
        .expect("broken");
    let trouble = migrate(&owner, Some(5)).await.expect("the others");
    assert!(
        trouble.len() == 1 && trouble[0].starts_with(&names[0]),
        "{trouble:?}"
    );
    let empty = in_database(&kit, &away).await;
    assert!(empty.is_err(), "an empty database in its place");
    let ready = "select count(*) from venue_place where ready";
    assert_eq!(kit.count(ready).await, 1);
}

/// The first venue was restored from a copy that is older than the newest venue. That one is still a place on its list.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_place_where_somebody_works_is_never_given_away(db: PgPool) {
    let kit = Kit::venue(db).await;
    let name = place(&kit).await;
    let login = kit.admin.connect_options().as_ref().clone();
    let its = PgPool::connect_with(login.database(&name)).await;
    let its = Kit::venue(its.expect("its database")).await;
    let worked = Entry {
        by: By::System,
        action: "test.done",
        booking: None,
        old: None,
        new: None,
        reason: None,
    };
    let mut db = its.app.db.acquire().await.expect("connection");
    let now = its.app.clock.now();
    activity::write(&mut db, now, worked).await.expect("a log");
    assert_eq!(
        migrate(&owner_url(&kit), Some(1)).await.expect("tables"),
        [""; 0]
    );
    assert_eq!(kit.count("select count(*) from venue_place").await, 0);
    let people = its.count("select count(*) from staff").await;
    assert!(people > 0, "its data is gone");
}

/// Every venue is fine, so the new version goes out. Nobody gets the place whose tables are old.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_trouble_with_an_empty_place_stops_no_venue(db: PgPool) {
    let kit = Kit::venue(db).await;
    let name = place(&kit).await;
    let mut its = in_database(&kit, &name).await.expect("its database");
    sqlx::query("update _sqlx_migrations set checksum = '' where version = 1")
        .execute(&mut its)
        .await
        .expect("broken");
    assert_eq!(
        migrate(&owner_url(&kit), Some(1)).await.expect("tables"),
        [""; 0]
    );
    let given: Option<String> = sqlx::query_scalar("select open_venue($1)")
        .bind(new_address())
        .fetch_one(&kit.app.db)
        .await
        .expect("an answer");
    assert_eq!(given, None);
}

/// The list comes from a copy, and this place was given to a venue after that.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_name_whose_database_is_gone_is_not_used_again(db: PgPool) {
    let kit = Kit::venue(db).await;
    let gone = format!("venue_{}", Uuid::new_v4().simple());
    run(&kit, "insert into venue_place values ($1, true)", &gone).await;
    assert_eq!(
        migrate(&owner_url(&kit), Some(2)).await.expect("tables"),
        [""; 0]
    );
    let places: Vec<String> = sqlx::query_scalar("select database from venue_place where ready")
        .fetch_all(&kit.admin)
        .await
        .expect("places");
    assert!(places.len() == 1 && places[0] != gone, "{places:?}");
    assert!(in_database(&kit, &gone).await.is_err(), "an empty one");
}

/// The page "Venues": a name, an owner and a code, and the new venue has somebody who can set it up.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_64_the_owner_adds_a_venue_on_a_page(db: PgPool) {
    let kit = Kit::venue(db).await;
    let name = place(&kit).await;
    let path = "/api/staff/venues";
    let carla = kit.sign_in_with_codes("Carla").await;
    let north = json!({"address": " North ", "name": "Dana", "email": "dana@example.com"});

    // Every wrong field is named at once, and nothing is used up by it.
    let wrong = json!({"address": "north courts", "name": "", "email": "dana"});
    let (status, says) = kit.post(path, &carla, wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    for field in ["address", "name", "email"] {
        assert!(says["fields"][field].is_string(), "{field}: {says}");
    }
    // A new link for a venue that has left does not add it again.
    let left =
        json!({"address": "north", "name": "Dana", "email": "dana@example.com", "again": true});
    let (status, says) = kit.post(path, &carla, left).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(says["fields"]["address"].is_string(), "{says}");
    let (status, added) = kit.post(path, &carla, north.clone()).await;
    assert_eq!(status, StatusCode::OK, "{added}");
    assert_eq!(added["address"], "https://north.courts.example");
    let link = added["link"].as_str().expect("a link");
    let its_page = "https://north.courts.example/staff/password#";
    assert!(link.starts_with(its_page), "{link}");

    // It is in the list at once. This program has not opened it yet: that takes `run`.
    let (_, list) = kit.get(path, &carla).await;
    let line = json!({
        "address": "https://north.courts.example", "database": name, "trade_name": null, "state": "opening",
    });
    let expected = json!({"home": "courts.example", "places": 0, "venues": [line]});
    assert_eq!(list, expected);
    assert!(!list.to_string().contains("dana"), "{list}");

    // Somebody types an address that is there already. Its owner's link must not end by that.
    let (status, says) = kit.post(path, &carla, north.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(says["fields"]["address"].is_string(), "{says}");

    // Lost the link, or typed the name wrong: "New link", and only the newest one counts.
    let dora =
        json!({"address": "north", "name": "Dora", "email": "dora@example.com", "again": true});
    let (status, again) = kit.post(path, &carla, dora).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_ne!(again["link"], added["link"]);
    let mut its = in_database(&kit, &name).await.expect("its database");
    let people: Vec<(String, String)> = sqlx::query_as("select name, role from staff")
        .fetch_all(&mut its)
        .await
        .expect("its people");
    assert_eq!(people, [("Dora".to_owned(), "owner".to_owned())]);
    let links: i64 = sqlx::query_scalar("select count(*) from staff_link")
        .fetch_one(&mut its)
        .await
        .expect("links");
    assert_eq!(links, 1);

    // No place is left for another one.
    let south = json!({"address": "south", "name": "Dana", "email": "dana@example.com"});
    let (status, says) = kit.post(path, &carla, south).await;
    assert_eq!(
        (status, &says["code"]),
        (StatusCode::CONFLICT, &json!("no_place"))
    );

    // Its owner has come. From now on nobody gets in there from here.
    sqlx::query("update staff set password_hash = 'x', totp_secret = '\\x01'")
        .execute(&mut its)
        .await
        .expect("a password");
    let eva = json!({"address": "north", "name": "Eva", "email": "eva@example.com", "again": true});
    let (status, says) = kit.post(path, &carla, eva).await;
    assert_eq!(
        (status, &says["code"]),
        (StatusCode::CONFLICT, &json!("owner_exists"))
    );

    // The log and the emails to the owners say who did it, and never the link.
    for did in [
        "select count(*) from activity_log where who = 'Carla' and action = 'venues.added'",
        "select count(*) from activity_log where who = 'Carla' and action = 'venues.invited'",
    ] {
        assert_eq!(kit.count(did).await, 1, "{did}");
    }
    let told = "select count(*) from email where kind = 'account_changed' and data::text like '%north.courts.example%'";
    assert_eq!(kit.count(told).await, 2);
    for kept in [
        "select count(*) from activity_log t where t::text like '%password#%'",
        "select count(*) from email t where t::text like '%password#%'",
        "select count(*) from request t where t::text like '%password#%'",
        "select count(*) from activity_log t where t::text ~ 'Dana|Dora'",
    ] {
        assert_eq!(kit.count(kept).await, 0, "{kept}");
    }
}

/// Owners of the other venues are owners only there.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_only_the_first_venue_has_the_page_for_venues(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    let carla = two.second.sign_in_with_codes("Carla").await;
    let form = json!({"address": "x", "name": "Dana", "email": "dana@example.com"});
    for (method, body) in [(Method::GET, Value::Null), (Method::POST, form)] {
        let path = "/api/staff/venues";
        let answer = two.ask(&two.second, method, path, &carla, body).await;
        assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    }
    let first = json!({
        "code": "made-up-setup-code", "name": "Dana", "email": "dana@example.com",
    });
    let path = "/api/staff/first";
    let answer = two.ask(&two.second, Method::POST, path, &As::Player, first);
    assert_eq!(answer.await.status(), StatusCode::BAD_REQUEST);
    for (kit, home) in [(&two.first, true), (&two.second, false)] {
        let carla = kit.sign_in("Carla").await;
        for (path, who) in [("/api/venue", &As::Player), ("/api/staff/me", &carla)] {
            let (_, says) = read(two.ask(kit, Method::GET, path, who, Value::Null).await).await;
            assert_eq!(says["home"], home, "{path}");
        }
    }
}

#[test]
fn fr_64_an_address_is_a_name_or_a_whole_address() {
    let at_home = |typed: &str| whole("https://courts.example", typed);
    for (typed, address) in [
        ("north", "https://north.courts.example"),
        (" North ", "https://north.courts.example"),
        ("court-2", "https://court-2.courts.example"),
        ("north.courts.example", "https://north.courts.example"),
        ("https://play.example/", "https://play.example"),
        ("http://play.example", "https://play.example"),
    ] {
        assert_eq!(at_home(typed).as_deref(), Ok(address), "{typed}");
    }
    let local = whole("http://localhost:8080", "north");
    assert_eq!(local.as_deref(), Ok("http://north.localhost:8080"));
    let long = "a".repeat(64);
    for typed in [
        "",
        "courts.example",
        "https://courts.example",
        "north courts",
        "-north",
        "north-",
        "north.",
        "north_2",
        "north/book",
        "play.example/north",
        "play.example:443",
        "play.example:x",
        "me@play.example",
        "niño",
        &long,
    ] {
        assert!(at_home(typed).is_err(), "{typed}");
    }
}

/// What `serve` does: the new venue answers and the one that left is gone, without a restart, and work goes on.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_64_a_new_venue_opens_while_the_program_runs(db: PgPool) {
    let kit = Kit::venue(db).await;
    let name = place(&kit).await;
    let url = reqwest::Url::parse(&owner_url(&kit)).expect("address");
    let settings = Settings {
        database_url: url.to_string(),
        ..(*kit.app.settings).clone()
    };
    let (stop, stopped) = watch::channel(false);
    let (web, work) = super::run(settings, stopped).await.expect("it runs");
    let ready = |host: String| {
        let request = Request::get(READY).header(header::HOST, host);
        let request = request.body(Body::empty()).expect("request");
        let web = web.clone();
        async move { web.oneshot(request).await.expect("answer").status() }
    };
    let becomes = async |host: &str, status: StatusCode| {
        for _ in 0..100 {
            if ready(host.to_owned()).await == status {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("{host} never answered {status}");
    };
    let address = new_address();
    becomes("courts.example", StatusCode::OK).await;
    becomes(host(&address), StatusCode::NOT_FOUND).await;
    let given: String = sqlx::query_scalar("select open_venue($1)")
        .bind(&address)
        .fetch_one(&kit.app.db)
        .await
        .expect("added");
    assert_eq!(given, name);
    becomes(host(&address), StatusCode::OK).await;
    becomes("courts.example", StatusCode::OK).await;
    run(&kit, "delete from other_venue where database = $1", &name).await;
    becomes(host(&address), StatusCode::NOT_FOUND).await;
    becomes("courts.example", StatusCode::OK).await;
    stop.send_replace(true);
    let stops = tokio::time::timeout(Duration::from_secs(20), work).await;
    stops.expect("it stops").expect("without trouble");
}

/// The list says who is served where. Nothing that a browser can reach may change it.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_the_running_app_cannot_change_the_list_of_venues(db: PgPool) {
    let kit = Kit::venue(db).await;
    for sql in [
        "insert into other_venue (database, address) values ('venue_x', 'https://x.example')",
        "update other_venue set address = 'https://x.example'",
        "delete from other_venue",
        "truncate other_venue",
        "insert into venue_place values ('venue_x', true)",
        "update venue_place set ready = true",
        "delete from venue_place",
        "truncate venue_place",
    ] {
        let refused = sqlx::query(sql).execute(&kit.app.db).await;
        assert!(refused.is_err(), "{sql}");
    }
    // What it can do is hand out a place, and that never puts one venue in front of another.
    run(
        &kit,
        "insert into other_venue values ($1, 'https://north.example')",
        "venue_north",
    )
    .await;
    place(&kit).await;
    let same_host = "select open_venue('http://north.example')";
    assert!(sqlx::query(same_host).execute(&kit.app.db).await.is_err());
}

#[test]
fn fr_64_connections_are_shared_out() {
    let shares = [1, 2, 4, 5, 10].map(connections);
    assert_eq!(shares, [20, 20, 10, 8, 4]);
    // While one generation takes over from the one before, or one version from another, both have theirs.
    assert!((1..=10).all(|n| 2 * n * connections(n as usize) < 97));
}

#[test]
fn fr_64_the_connections_are_shared() {
    // PostgreSQL takes 100, and 10 of them are not for venues.
    let each = [1, 2, 3, 5, 10, 30].map(|venues| at_once(90, venues));
    assert_eq!(each, [20, 20, 15, 9, 4, 4]);
    assert_eq!(at_once(290, 30), 4);
    assert_eq!((room(90), room(290)), (30, 96));
}

/// Without a setting there is room for 30 venues, and as many databases wait as one deploy makes.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_64_nine_places_are_ready_after_each_deploy(db: PgPool) {
    let kit = Kit::venue(db).await;
    let planned = "select count(*) from venue_place";
    // Only the list. Nine databases would take long, and another test makes some.
    let mut home = PgConnection::connect(&owner_url(&kit))
        .await
        .expect("the owner");
    for (others, expected) in [(0, 9), (20, 9), (25, 4), (29, 0), (31, 0)] {
        let lists = "delete from other_venue; delete from venue_place;";
        let venues = format!(
            "{lists} insert into other_venue (database, address)
               select 'venue_' || n, 'https://' || n || '.example' from generate_series(1, {others}) n"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(venues))
            .execute(&mut home)
            .await
            .expect("venues");
        places::plan(&mut home, room(90)).await.expect("the list");
        assert_eq!(kit.count(planned).await, expected, "{others} others");
    }
    sqlx::raw_sql("delete from other_venue; delete from venue_place")
        .execute(&mut home)
        .await
        .expect("tidy");
}
