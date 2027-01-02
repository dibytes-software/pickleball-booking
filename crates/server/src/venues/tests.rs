//! Two venues in one installation. Both have the same courts, people, numbers of rows and prices, so a mix-up shows.

use axum::body::Body;
use axum::http::Method;
use axum::response::Response;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::{ConnectOptions, PgPool};
use uuid::Uuid;

use super::*;
use crate::auth;
use crate::testkit::{As, Kit, manila};

fn owner_url(kit: &Kit) -> String {
    kit.admin.connect_options().to_url_lossy().to_string()
}

/// An address that no other test has: all of them share one PostgreSQL.
fn new_address() -> String {
    format!("https://{}.example", Uuid::new_v4().simple())
}

/// The test venue twice, each in a database of its own. They do not know of each other yet: that takes `Two::of`.
pub(crate) async fn twins(db: PgPool) -> (Kit, Kit) {
    let first = Kit::venue(db).await;
    let address = new_address();
    let name = add(&owner_url(&first), &first.app.settings.public_url, &address)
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

#[sqlx::test(migrations = "../../migrations")]
async fn fr_64_a_venue_is_added_once_and_gets_every_later_table(db: PgPool) {
    let kit = Kit::venue(db).await;
    let (owner, first) = (owner_url(&kit), kit.app.settings.public_url.clone());
    let address = new_address();
    let name = add(&owner, &first, &address).await.expect("added");
    assert_eq!(add(&owner, &first, &address).await.expect("again"), name);

    // Two addresses that would share one database, the first venue, and what is no address.
    let twin = address.replacen("https://", "https://a.", 1);
    add(&owner, &first, &twin).await.expect("a third venue");
    let too_near = address.replacen("https://", "https://a-", 1);
    let too_long = format!("https://{}.example", "a".repeat(60));
    let plain = new_address().replace("https:", "http:");
    for refused in [
        &too_near,
        &too_long,
        &first,
        &first.replace("https:", "http:"),
        &plain,
        "courts-2.example",
        "https://courts-2.example/",
        "https://courts-2.example/north",
        "https://",
        "",
    ] {
        assert!(add(&owner, &first, refused).await.is_err(), "{refused}");
    }
    assert_eq!(kit.count("select count(*) from other_venue").await, 2);

    // One database is away, and the tables of another cannot be changed. Nobody makes an empty one in place of the first,
    // and the others get their tables all the same.
    let (away, its_address) = (format!("venue_{}", Uuid::new_v4().simple()), new_address());
    sqlx::query("insert into other_venue (database, address) values ($1, $2)")
        .bind(&away)
        .bind(&its_address)
        .execute(&kit.admin)
        .await
        .expect("a line");
    let at = |database: &str| {
        let login = kit.admin.connect_options().as_ref().clone();
        let login = login.database(database);
        async move { PgConnection::connect_with(&login).await }
    };
    assert_eq!(migrate(&owner).await.expect("tables"), [""; 0]);
    assert!(at(&away).await.is_err(), "an empty database in its place");
    let forget = "update _sqlx_migrations set checksum = '' where version = 1";
    let mut its = at(&name).await.expect("its database");
    sqlx::query(forget).execute(&mut its).await.expect("broken");
    let trouble = migrate(&owner).await.expect("the others");
    assert!(
        trouble.len() == 1 && trouble[0].starts_with(&name),
        "{trouble:?}"
    );

    // Only adding it makes it, also when that was cut off.
    let made = add(&owner, &first, &its_address).await.expect("finished");
    assert_eq!(made, away);
    for database in [name.clone(), away] {
        let mut its = at(&database).await.expect("its database");
        let changes: i64 =
            sqlx::query_scalar("select count(*) from _sqlx_migrations where success")
                .fetch_one(&mut its)
                .await
                .expect("changes");
        assert_eq!(
            changes,
            crate::MIGRATIONS.iter().count() as i64,
            "{database}"
        );
        // Nobody works there and nothing is set, as on the first day of the first venue.
        let rows: i64 = sqlx::query_scalar("select count(*) from staff")
            .fetch_one(&mut its)
            .await
            .expect("staff");
        assert_eq!(rows, 0, "{database}");
    }

    // A venue has left, and its database is still there. Another address of the same name must not get it.
    sqlx::query("delete from other_venue where address = $1")
        .bind(&address)
        .execute(&kit.admin)
        .await
        .expect("left");
    let alike = address.replace(".example", "-example");
    let refused = add(&owner, &first, &alike).await.expect_err("its data");
    assert!(refused.to_string().contains(&name), "{refused}");
    assert_eq!(kit.count("select count(*) from other_venue").await, 2);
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
    ] {
        let refused = sqlx::query(sql).execute(&kit.app.db).await;
        assert!(refused.is_err(), "{sql}");
    }
}

#[test]
fn fr_64_connections_are_shared_out() {
    let shares = [1, 2, 4, 5, 12].map(connections);
    assert_eq!(shares, [20, 20, 10, 8, 8]);
}
