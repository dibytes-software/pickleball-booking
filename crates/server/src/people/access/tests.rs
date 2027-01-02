//! Signing in, passwords, links, staff accounts, limits and headers, over the real addresses.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use serde_json::{Value, json};
use sqlx::PgPool;
use totp_rs::Totp;
use uuid::Uuid;

use super::{Limits, check_settings, codes, first_owner, passwords, strangers};
use crate::auth;
use crate::config::Settings;
use crate::testkit::{As, Kit};

const OLD: &str = "seven wet paddles";
const NEW: &str = "nine dry lemons fall";

const OK: StatusCode = StatusCode::OK;
const DONE: StatusCode = StatusCode::NO_CONTENT;
const WHO: StatusCode = StatusCode::UNAUTHORIZED;
const NO: StatusCode = StatusCode::FORBIDDEN;
const LOCKED: StatusCode = StatusCode::LOCKED;
const GONE: StatusCode = StatusCode::NOT_FOUND;

/// The test venue; Ben, Mia and Carla have the password OLD since 1 March, and Carla has an authenticator app.
async fn staffed(db: PgPool) -> (Kit, Totp) {
    let kit = Kit::venue(db).await;
    let hash = passwords::new_hash(OLD).await.expect("hash");
    sqlx::query("update staff set password_hash = $1")
        .bind(hash)
        .execute(&kit.admin)
        .await
        .expect("passwords");
    let carla = kit
        .count("select id::bigint from staff where name = 'Carla'")
        .await;
    let carla = i32::try_from(carla).expect("id");
    let sealed = codes::new_secret(&kit.app, carla).expect("sealed");
    sqlx::query("update staff set totp_secret = $2 where id = $1")
        .bind(carla)
        .bind(&sealed)
        .execute(&kit.admin)
        .await
        .expect("secret");
    let totp = codes::authenticator(&kit.app, carla, &sealed, None).expect("app");
    (kit, totp)
}

/// Both venues share one SECRET_KEY, and Carla has the same number at each. Her secret of one venue, copied to the
/// other, would let her in there with her own authenticator app.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_sealed_secret_opens_only_at_its_venue(db: PgPool) {
    let (first, second) = crate::venues::tests::twins(db).await;
    let sealed = codes::new_secret(&first.app, 3).expect("sealed");
    for (kit, opens) in [(&first, true), (&second, false)] {
        sqlx::query("update staff set totp_secret = $1 where id = 3")
            .bind(&sealed)
            .execute(&kit.admin)
            .await
            .expect("copied");
        let checked = codes::check_key(&kit.app).await;
        assert_eq!(checked.is_ok(), opens, "{}", kit.app.name);
    }
}

/// What the authenticator app shows now.
fn shown(kit: &Kit, totp: &Totp) -> String {
    let now = u64::try_from(kit.app.clock.now().as_second()).expect("after 1970");
    totp.generate(now).to_string()
}

async fn read(answer: Response) -> (StatusCode, Value) {
    let status = answer.status();
    let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
    let body = serde_json::from_slice(&bytes.expect("body")).unwrap_or(Value::Null);
    (status, body)
}

/// The session in the cookie that an answer sets.
fn session_in(answer: &Response) -> Option<String> {
    let cookie = answer.headers().get(header::SET_COOKIE)?;
    let text = cookie.to_str().expect("text");
    let (value, rest) = text.split_once(';').expect("attributes");
    assert_eq!(
        rest, " Path=/; Max-Age=43200; Secure; HttpOnly; SameSite=Strict",
        "NFR-17: scripts cannot read it and other sites cannot use it"
    );
    let token = value.strip_prefix("__Host-session=").expect("name");
    Some(token.to_owned())
}

/// Signs in like the page does. The session is there when it worked.
async fn sign_in(kit: &Kit, email: &str, password: &str, code: &str) -> (StatusCode, Value, As) {
    let body = json!({"email": email, "password": password, "code": code}).to_string();
    let path = "/api/staff/sign-in";
    let request = kit
        .request(Method::POST, path, &As::Player, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body));
    let answer = kit.answer(request.expect("request")).await;
    let token = session_in(&answer);
    let (status, body) = read(answer).await;
    assert_eq!(
        status == OK,
        token.is_some(),
        "a cookie only when it worked"
    );
    (status, body, As::Staff(token.unwrap_or_default()))
}

async fn ben(kit: &Kit) -> As {
    let (status, _, ben) = sign_in(kit, "ben@example.com", OLD, "").await;
    assert_eq!(status, OK);
    ben
}

/// Changes one's own password like the page does, and goes on with the session of the answer.
async fn change(kit: &Kit, who: &As, old: &str, new: &str) -> (StatusCode, As) {
    let body = json!({"old_password": old, "new_password": new}).to_string();
    let request = kit
        .request(Method::POST, "/api/staff/password", who, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body));
    let answer = kit.answer(request.expect("request")).await;
    let session = session_in(&answer).unwrap_or_default();
    (answer.status(), As::Staff(session))
}

async fn me(kit: &Kit, who: &As) -> StatusCode {
    kit.get("/api/staff/me", who).await.0
}

/// What the link in the last email for this address carries after the #.
async fn mailed(kit: &Kit, email: &str) -> String {
    let link: String = sqlx::query_scalar(
        "select data->>'link' from email where kind = 'set_password' and to_address = $1
         order by created_at desc, id desc limit 1",
    )
    .bind(email)
    .fetch_one(&kit.admin)
    .await
    .expect("an email with a link");
    let token = link.strip_prefix("https://courts.example/staff/password#");
    token.expect("our own address").to_owned()
}

async fn with_link(kit: &Kit, method: Method, token: &str, body: Value) -> (StatusCode, Value) {
    let request = kit
        .request(method, "/api/staff/link", &As::Player, Uuid::now_v7())
        .header(header::AUTHORIZATION, format!("Link {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()));
    read(kit.answer(request.expect("request")).await).await
}

/// The picture that an invited owner scans.
fn qr(kit: &Kit, token: &str) -> Request<Body> {
    let path = "/api/staff/link/qr.png";
    let request = kit
        .request(Method::GET, path, &As::Player, Uuid::now_v7())
        .header(header::AUTHORIZATION, format!("Link {token}"));
    request.body(Body::empty()).expect("request")
}

async fn forgot(kit: &Kit, email: &str) {
    let body = json!({"email": email});
    let (status, _) = kit
        .post("/api/staff/password/forgot", &As::Player, body)
        .await;
    assert_eq!(status, DONE);
}

async fn put(kit: &Kit, path: &str, who: &As, body: Value) -> (StatusCode, Value) {
    kit.send(Method::PUT, path, who, Uuid::now_v7(), body).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_51_lock(db: PgPool) {
    let (kit, _) = staffed(db).await;
    kit.at("2027-03-03 19:00:00");
    for _ in 0..4 {
        let (status, body, _) = sign_in(&kit, "ben@example.com", "wrong wrong wrong", "").await;
        assert_eq!((status, body["code"].as_str()), (WHO, Some("wrong")));
    }
    ben(&kit).await;
    for expected in [WHO, WHO, WHO, WHO, LOCKED] {
        let (status, ..) = sign_in(&kit, "ben@example.com", "wrong wrong wrong", "").await;
        assert_eq!(status, expected);
    }
    kit.at("2027-03-03 19:14:59");
    let (status, body, _) = sign_in(&kit, "ben@example.com", OLD, "").await;
    assert_eq!((status, body["code"].as_str()), (LOCKED, Some("locked")));
    kit.at("2027-03-03 19:15:00");
    ben(&kit).await;
    // After a lock the count starts again: it takes five wrong ones once more.
    for time in ["19:15:00", "19:30:00"] {
        kit.at(&format!("2027-03-03 {time}"));
        for expected in [WHO, WHO, WHO, WHO, LOCKED] {
            let (status, ..) = sign_in(&kit, "ben@example.com", "wrong wrong wrong", "").await;
            assert_eq!(status, expected, "{time}");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn gv_52_age_and_time_limits(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    kit.at("2027-03-30 23:59:59");
    let (_, body, _) = sign_in(&kit, "ben@example.com", OLD, "").await;
    assert_eq!(body["password_due"], false);
    kit.at("2027-03-31 00:00:00");
    let (_, body, carla) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &totp)).await;
    assert_eq!(body["password_due"], true);
    let (status, body) = kit
        .post("/api/staff/settings/staff/1/invite", &carla, Value::Null)
        .await;
    assert_eq!((status, body["code"].as_str()), (NO, Some("password_due")));

    kit.at("2027-03-03 14:00:00");
    let ben_ = ben(&kit).await;
    kit.at("2027-03-03 14:59:59");
    // The page asks by itself: that works, but nobody has clicked.
    let by_itself = kit
        .request(Method::GET, "/api/staff/me", &ben_, Uuid::now_v7())
        .header("background", "1")
        .body(Body::empty());
    let by_itself = kit.answer(by_itself.expect("request")).await;
    assert_eq!(by_itself.status(), OK);
    kit.at("2027-03-03 15:00:00");
    assert_eq!(me(&kit, &ben_).await, WHO);

    kit.at("2027-03-04 08:00:00");
    let ben_ = ben(&kit).await;
    for hour in 8..20 {
        for minute in ["30:00", "59:59"] {
            kit.at(&format!("2027-03-04 {hour:02}:{minute}"));
            assert_eq!(
                me(&kit, &ben_).await,
                OK,
                "still working at {hour}:{minute}"
            );
        }
    }
    kit.at("2027-03-04 20:00:00");
    assert_eq!(me(&kit, &ben_).await, WHO);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_53_signing_in(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    let first = ben(&kit).await;
    assert_eq!(me(&kit, &first).await, OK);
    let second = ben(&kit).await;
    assert_eq!(me(&kit, &first).await, WHO, "one person, one active screen");
    assert_eq!(me(&kit, &second).await, OK);

    let carla = |code: String| {
        let kit = &kit;
        async move { sign_in(kit, "Carla@Example.com ", OLD, &code).await }
    };
    let (status, body, _) = carla(String::new()).await;
    assert_eq!((status, body["code"].as_str()), (WHO, Some("code_needed")));
    let code = shown(&kit, &totp);
    let (status, body, session) = carla(code.clone()).await;
    assert_eq!(status, OK, "{body}");
    assert_eq!(
        (&body["role"], &body["name"]),
        (&json!("owner"), &json!("Carla"))
    );
    assert_eq!(body["setup_missing"], json!([]));
    assert_eq!(body["signed_in_until"], "2027-03-01T02:00:00Z");
    assert_eq!(me(&kit, &session).await, OK);
    let (status, body, _) = carla(code).await;
    assert_eq!((status, body["code"].as_str()), (WHO, Some("code_wrong")));

    let mut db = kit.app.db.acquire().await.expect("connection");
    let id = kit
        .count("select id::bigint from staff where name = 'Carla'")
        .await;
    let id = i32::try_from(id).expect("id");
    let backup = codes::new_backup_codes(&mut db, id).await.expect("codes");
    assert_eq!(backup.len(), 10);
    // The dashes are only there for the eye.
    assert_eq!(
        carla(backup[0].replace('-', " ").to_lowercase()).await.0,
        OK
    );
    assert_eq!(carla(backup[0].clone()).await.0, WHO, "each counts once");
    assert_eq!(carla(backup[1].clone()).await.0, OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_54_passwords(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    let ben_ = ben(&kit).await;
    for (old, new, field) in [
        (OLD, "short", "new_password"),
        (OLD, "Test Courts 2027", "new_password"),
        (OLD, OLD, "new_password"),
        ("not my password", NEW, "old_password"),
    ] {
        let body = json!({"old_password": old, "new_password": new});
        let (status, body) = kit.post("/api/staff/password", &ben_, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["fields"][field].is_string(), "{body}");
    }
    // Due after 30 days: the own password can still be changed, and then everything works again.
    kit.at("2027-03-31 08:00:00");
    let (_, body, ben_) = sign_in(&kit, "ben@example.com", OLD, "").await;
    assert_eq!(body["password_due"], true);
    let (status, ben_) = change(&kit, &ben_, OLD, NEW).await;
    assert_eq!(status, DONE);
    assert_eq!(
        kit.get("/api/staff/me", &ben_).await.1["password_due"],
        false
    );
    assert_eq!(sign_in(&kit, "ben@example.com", OLD, "").await.0, WHO);

    // Forgotten: by email, and the old one stops working.
    forgot(&kit, "BEN@example.com").await;
    let token = mailed(&kit, "ben@example.com").await;
    let (_, info) = with_link(&kit, Method::GET, &token, Value::Null).await;
    assert_eq!(
        info,
        json!({"purpose": "reset", "name": "Ben", "role": "clerk", "needs_code": false, "authenticator": null})
    );
    let third = "eleven slow turtles";
    let (status, body) = with_link(&kit, Method::POST, &token, json!({"password": third})).await;
    assert_eq!((status, body), (OK, json!({"backup_codes": []})));
    assert_eq!(sign_in(&kit, "ben@example.com", NEW, "").await.0, WHO);
    assert_eq!(sign_in(&kit, "ben@example.com", third, "").await.0, OK);

    // The owner changes it only with a code.
    let (_, _, carla) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &totp)).await;
    let body = json!({"old_password": OLD, "new_password": NEW});
    let (status, answer) = kit.post("/api/staff/password", &carla, body).await;
    assert_eq!((status, answer["code"].as_str()), (NO, Some("code_needed")));
}

/// On day 30 a new password is due. The link for a forgotten one is no way around that.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_54_a_reset_link_refuses_the_password_that_is_due(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    kit.at("2027-03-31 08:00:00");
    for (email, code) in [
        ("ben@example.com", Value::Null),
        ("carla@example.com", json!(shown(&kit, &totp))),
    ] {
        forgot(&kit, email).await;
        let token = mailed(&kit, email).await;
        let same = json!({"password": OLD, "code": code});
        let (status, body) = with_link(&kit, Method::POST, &token, same).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(body["fields"]["password"].is_string(), "{body}");
        // Neither the link nor the code is used up by that.
        let new = json!({"password": NEW, "code": code});
        assert_eq!(with_link(&kit, Method::POST, &token, new).await.0, OK);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_reset_link(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    kit.at("2027-03-05 10:00:00");
    // The same answer whether or not somebody has the address, and one email a minute at most.
    forgot(&kit, "nobody@example.com").await;
    forgot(&kit, "mia@example.com").await;
    forgot(&kit, "mia@example.com").await;
    assert_eq!(kit.count("select count(*) from email").await, 1);
    let mia = mailed(&kit, "mia@example.com").await;
    let set = json!({"password": NEW});
    assert_eq!(with_link(&kit, Method::POST, &mia, set.clone()).await.0, OK);
    assert_eq!(
        with_link(&kit, Method::POST, &mia, set.clone()).await.0,
        GONE,
        "used twice"
    );
    assert_eq!(
        with_link(&kit, Method::GET, &mia, Value::Null).await.0,
        GONE
    );

    forgot(&kit, "ben@example.com").await;
    let late = mailed(&kit, "ben@example.com").await;
    kit.at("2027-03-05 10:59:59");
    assert_eq!(with_link(&kit, Method::GET, &late, Value::Null).await.0, OK);
    kit.at("2027-03-05 11:00:00");
    assert_eq!(
        with_link(&kit, Method::POST, &late, set).await.0,
        GONE,
        "after an hour"
    );

    forgot(&kit, "carla@example.com").await;
    let carla = mailed(&kit, "carla@example.com").await;
    let (_, info) = with_link(&kit, Method::GET, &carla, Value::Null).await;
    assert_eq!(
        (&info["needs_code"], &info["authenticator"]),
        (&json!(true), &Value::Null)
    );
    for token in [carla.as_str(), "unknown"] {
        let (status, body) = read(kit.answer(qr(&kit, token)).await).await;
        assert_eq!((status, body["code"].as_str()), (GONE, Some("not_found")));
    }
    for code in [
        Value::Null,
        json!(""),
        json!("000000"),
        json!("ABCD-EFGH-IJKL-MNOP"),
    ] {
        let body = json!({"password": NEW, "code": code});
        let (status, body) = with_link(&kit, Method::POST, &carla, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["fields"]["code"].is_string(), "{body}");
    }
    assert_eq!(sign_in(&kit, "carla@example.com", NEW, "").await.0, WHO);
    let body = json!({"password": NEW, "code": shown(&kit, &totp)});
    assert_eq!(with_link(&kit, Method::POST, &carla, body).await.0, OK);
    kit.at("2027-03-05 11:01:00");
    let (status, ..) = sign_in(&kit, "carla@example.com", NEW, &shown(&kit, &totp)).await;
    assert_eq!(status, OK, "the authenticator app is still the same");
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_six_tries_and_nothing_to_learn(db: PgPool) {
    let (kit, _) = staffed(db).await;
    sqlx::query("update staff set switched_off_at = '2027-03-01T00:00:00Z' where name = 'Mia'")
        .execute(&kit.admin)
        .await
        .expect("switched off");
    let mut seen = Vec::new();
    // Someone who works here, someone who does not any more (with the right password), and nobody at all.
    for (email, password) in [
        ("ben@example.com", "wrong wrong wrong"),
        ("mia@example.com", OLD),
        ("nobody@example.com", "wrong wrong wrong"),
        ("no\0body", "wrong wrong wrong"),
    ] {
        let mut answers = Vec::new();
        for _ in 0..6 {
            let (status, body, _) = sign_in(&kit, email, password, "").await;
            answers.push((status, body));
        }
        seen.push(answers);
    }
    assert_eq!(seen[0][3].0, WHO);
    assert_eq!((seen[0][4].0, seen[0][5].0), (LOCKED, LOCKED));
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0], seen[2]);
    assert_eq!(seen[0], seen[3]);
    // A lock ends after 15 minutes for a stranger too.
    kit.at("2027-03-01 09:15:00");
    let (status, ..) = sign_in(&kit, "nobody@example.com", OLD, "").await;
    assert_eq!(status, WHO);
}

/// The whole list is compared beside it, in `passwords.rs`. Here one of the 3,000 goes both ways to a new password.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_a_common_one_is_refused_by_the_server(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let session = ben(&kit).await;
    let sentence = json!("Many people use this password, or it is a name. Choose another one");
    let new = json!({"old_password": OLD, "new_password": "CrashOverride"});
    let (status, body) = kit.post("/api/staff/password", &session, new).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["fields"], json!({ "new_password": sentence }));
    forgot(&kit, "ben@example.com").await;
    let link = mailed(&kit, "ben@example.com").await;
    let new = json!({"password": "crashoverride"});
    let (status, body) = with_link(&kit, Method::POST, &link, new).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["fields"], json!({ "password": sentence }));
}

/// Ben's count begins anew when he signs in. If that never happened to an email that nobody has, four wrong tries
/// today and one tomorrow would tell who works here.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_the_lock_does_not_tell_who_works_here(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let wrong = "wrong wrong wrong";
    let stranger = async |n: usize| {
        let email = format!("nobody{n}@example.com");
        let tries = strangers::take_try(&kit.app, &email, kit.app.clock.now());
        tries.await.ok()
    };
    for _ in 0..4 {
        for email in ["ben@example.com", "mia@example.com"] {
            assert_eq!(sign_in(&kit, email, wrong, "").await.0, WHO);
        }
        for n in 0..200 {
            stranger(n).await;
        }
    }
    // Half of the strangers are locked already.
    for n in 100..200 {
        assert_eq!(stranger(n).await, Some(5));
    }
    // Behind a lock nothing is written, as with Mia: a disk that has to write answers later.
    let rows = "select string_agg(concat(ctid, xmax), ' ' order by who) from unknown_sign_in";
    let rows = async || sqlx::query_scalar(rows).fetch_one(&kit.admin).await;
    let before: String = rows().await.expect("rows");
    assert_eq!(stranger(150).await, None);
    assert_eq!(rows().await.ok(), Some(before));
    kit.at("2027-03-01 09:05:00");
    ben(&kit).await;
    assert_eq!(sign_in(&kit, "ben@example.com", wrong, "").await.0, WHO);
    let mia = sign_in(&kit, "mia@example.com", wrong, "").await.0;
    assert_eq!(mia, LOCKED, "she has not signed in");
    let mut tries = Vec::new();
    for n in 0..100 {
        tries.extend(stranger(n).await);
    }
    let like = |count: i16| tries.iter().filter(|tries| **tries == count).count();
    assert!(like(1) > 0, "nobody begins anew like Ben");
    assert!(like(5) > 0, "nobody is locked like Mia");
    assert_eq!(like(1) + like(5), 100);
    let mut open = 0;
    for n in 100..200 {
        open += i32::from(stranger(n).await.is_some());
    }
    assert_eq!(open, 0, "Ben could not have signed in behind a lock either");

    // A new password by link opens Mia's lock, and those of the strangers that are like her.
    forgot(&kit, "mia@example.com").await;
    let link = mailed(&kit, "mia@example.com").await;
    let (status, _) = with_link(&kit, Method::POST, &link, json!({"password": NEW})).await;
    assert_eq!(status, OK);
    for n in 100..200 {
        open += i32::from(stranger(n).await.is_some());
    }
    assert!((1..100).contains(&open), "{open} locks ended with hers");
}

/// Both forget old tries after a day. Nothing about a stranger is kept longer, and the email is never written down.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_old_tries_are_forgotten_for_everybody(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let wrong = &Uuid::new_v4().to_string();
    let both = ["ben@example.com", "nobody@example.com"];
    for _ in 0..4 {
        for email in both {
            assert_eq!(sign_in(&kit, email, wrong, "").await.0, WHO);
        }
    }
    kit.at("2027-03-02 09:00:00");
    for email in both {
        for expected in [WHO, WHO, WHO, WHO, LOCKED] {
            assert_eq!(sign_in(&kit, email, wrong, "").await.0, expected, "{email}");
        }
    }
    let kept = "select count(*) from unknown_sign_in where length(who) = 32";
    assert_eq!(kit.count(kept).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_many_at_the_same_moment(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let tries = (0..12).map(|_| sign_in(&kit, "ben@example.com", "wrong wrong wrong", ""));
    let answers = futures_util::future::join_all(tries).await;
    let looked_at = answers.iter().filter(|(status, ..)| *status == WHO).count();
    assert_eq!(looked_at, 4, "the fifth locks, whatever the order");
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_51_staff_accounts(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let ben_ = ben(&kit).await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let staff = "/api/staff/settings/staff";
    let leo = json!({"name": "Leo", "email": "leo@example.com", "role": "clerk", "active": true});
    let (status, body) = kit.post(staff, &carla, leo.clone()).await;
    assert_eq!(status, OK, "{body}");
    let (status, body) = kit.post(staff, &carla, leo).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["fields"]["email"].is_string());

    // Leo sets his own password with the link and can work.
    let token = mailed(&kit, "leo@example.com").await;
    let (_, info) = with_link(&kit, Method::GET, &token, Value::Null).await;
    assert_eq!(
        (&info["purpose"], &info["name"]),
        (&json!("invite"), &json!("Leo"))
    );
    let body = json!({"password": NEW});
    assert_eq!(with_link(&kit, Method::POST, &token, body).await.0, OK);
    assert_eq!(sign_in(&kit, "leo@example.com", NEW, "").await.0, OK);

    // Switched off: his next click is refused.
    assert_eq!(me(&kit, &ben_).await, OK);
    let id = kit
        .count("select id::bigint from staff where name = 'Ben'")
        .await;
    let off = json!({"name": "Ben", "email": "ben@example.com", "role": "clerk", "active": false});
    let (status, _) = put(&kit, &format!("{staff}/{id}"), &carla, off).await;
    assert_eq!(status, OK);
    assert_eq!(me(&kit, &ben_).await, WHO);
    assert_eq!(
        kit.count("select count(*) from staff where name = 'Ben'")
            .await,
        1
    );
    let other =
        json!({"name": "Ben Cruz", "email": "ben@example.com", "role": "owner", "active": false});
    let (status, _) = put(&kit, &format!("{staff}/{id}"), &carla, other).await;
    assert_eq!(status, OK);

    let log: Vec<(String, Value)> = sqlx::query_as(
        "select action, jsonb_build_array(who, old_value, new_value) from activity_log order by id",
    )
    .fetch_all(&kit.admin)
    .await
    .expect("log");
    let added = json!(["Carla", null, {"name": "Leo", "email": "l…@example.com", "role": "clerk"}]);
    assert_eq!(log[0], ("staff.added".into(), added));
    assert_eq!(log[1].0, "staff.password_set");
    // Whose account it was, by the name that everybody knew until then.
    let off = json!(["Carla", {"active": true}, {"active": false, "person": "Ben"}]);
    assert_eq!(log[2], ("staff.switched_off".into(), off));
    let other = json!(["Carla", {"name": "Ben", "role": "clerk"},
        {"name": "Ben Cruz", "role": "owner", "person": "Ben"}]);
    assert_eq!(log[3], ("staff.changed".into(), other));
    let told = "select count(*) from email where kind = 'account_changed' and to_address = 'carla@example.com'";
    assert_eq!(kit.count(told).await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_51_one_owner_always_stays_and_a_new_one_needs_the_app(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let of = |name: &'static str| {
        let kit = &kit;
        async move {
            let sql = match name {
                "Ben" => "select id::bigint from staff where name = 'Ben'",
                _ => "select id::bigint from staff where name = 'Carla'",
            };
            format!("/api/staff/settings/staff/{}", kit.count(sql).await)
        }
    };
    let account = |name: &str, role: &str, active: bool| {
        let email = format!("{}@example.com", name.to_lowercase());
        json!({"name": name, "email": email, "role": role, "active": active})
    };
    for change in [
        account("Carla", "clerk", true),
        account("Carla", "owner", false),
    ] {
        let (status, body) = put(&kit, &of("Carla").await, &carla, change).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::CONFLICT, Some("last_owner"))
        );
    }
    // Ben becomes owner. Until his authenticator app is set up he can neither sign in nor take Carla's place.
    let (status, _) = put(
        &kit,
        &of("Ben").await,
        &carla,
        account("Ben", "owner", true),
    )
    .await;
    assert_eq!(status, OK);
    assert_eq!(sign_in(&kit, "ben@example.com", OLD, "").await.0, NO);
    let (status, _) = put(
        &kit,
        &of("Carla").await,
        &carla,
        account("Carla", "clerk", true),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let token = mailed(&kit, "ben@example.com").await;
    let (_, info) = with_link(&kit, Method::GET, &token, Value::Null).await;
    assert_eq!(info["needs_code"], false);
    let key = info["authenticator"]["key"]
        .as_str()
        .expect("a key to type");
    let uri =
        format!("otpauth://totp/Test%20Courts:ben%40example.com?secret={key}&issuer=Test%20Courts");
    assert_eq!(info["authenticator"]["uri"], uri);
    let png = kit.answer(qr(&kit, &token)).await;
    assert_eq!(png.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(png.headers()[header::CACHE_CONTROL], "no-store");
    let png = axum::body::to_bytes(png.into_body(), usize::MAX).await;
    assert_eq!(png.expect("picture"), papers::qr_png(&uri));
    let secret = totp_rs::Secret::try_from_base32(key).expect("base32");
    let app = totp_rs::Builder::new()
        .with_secret(secret)
        .build()
        .expect("app");
    let body = json!({"password": NEW, "code": "123"});
    assert_eq!(
        with_link(&kit, Method::POST, &token, body).await.0,
        StatusCode::BAD_REQUEST
    );
    let body = json!({"password": NEW, "code": shown(&kit, &app)});
    let (status, body) = with_link(&kit, Method::POST, &token, body).await;
    assert_eq!(status, OK);
    let used = read(kit.answer(qr(&kit, &token)).await).await;
    assert_eq!((used.0, used.1["code"].as_str()), (GONE, Some("not_found")));
    let codes = body["backup_codes"].as_array().expect("codes").clone();
    assert_eq!(codes.len(), 10);
    let code = codes[0].as_str().expect("text");
    let answers: Vec<String> = sqlx::query_scalar("select answer::text from request")
        .fetch_all(&kit.admin)
        .await
        .expect("answers");
    assert!(
        !answers.join("\n").contains(code),
        "shown once, never saved"
    );
    assert_eq!(sign_in(&kit, "ben@example.com", NEW, code).await.0, OK);

    let (status, _) = put(
        &kit,
        &of("Carla").await,
        &carla,
        account("Carla", "clerk", true),
    )
    .await;
    assert_eq!(status, OK, "now there is another owner");
    let (status, body) = kit.get("/api/staff/me", &carla).await;
    assert_eq!((status, body["code"].as_str()), (WHO, Some("sign_in")));
}

/// "No secret is in what a browser receives": every address, answered and refused, with every setting that is secret
/// set to something that can be found again.
#[sqlx::test(migrations = "../../migrations")]
async fn configuration_no_secret_reaches_the_browser(db: PgPool) {
    let (kit, _) = staffed(db).await;
    const FOUND: &str = "made-up-secret-setting";
    let kit = kit.with(|app| {
        let mut settings = (*app.settings).clone();
        let Settings {
            database_url,
            resend_api_key,
            metrics_token,
            ..
        } = &mut settings;
        for secret in [database_url, resend_api_key, metrics_token] {
            *secret = FOUND.to_owned();
        }
        app.settings = std::sync::Arc::new(settings);
    });
    let secrets = [
        FOUND,
        &kit.app.settings.secret_key,
        &kit.app.settings.resend_webhook_secret,
        // The same two without the signs around them.
        "bWFkZS11cC1mb3ItdGVzdHM",
        "$argon2id$",
    ];
    let mut looked_at = 0;
    for (method, path, _) in crate::routes::all(&kit.app).list {
        for form in ["{}", "nonsense"] {
            let carla = kit.sign_in_with_codes("Carla").await;
            let path = path.replace("{day}", "2027-03-03").replace(['{', '}'], "");
            let request = kit
                .request(method.clone(), &path, &carla, Uuid::now_v7())
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(form));
            let answer = kit.answer(request.expect("request")).await;
            let mut text = format!("{:?}", answer.headers());
            let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
            text.push_str(&String::from_utf8_lossy(&body.expect("body")));
            for secret in secrets {
                assert!(
                    !text.contains(secret),
                    "{method} {path} answers with a secret"
                );
            }
            looked_at += 1;
        }
    }
    assert!(looked_at > 20);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_former_clerk(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let session = ben(&kit).await;
    forgot(&kit, "ben@example.com").await;
    let link = mailed(&kit, "ben@example.com").await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let id = kit
        .count("select id::bigint from staff where name = 'Ben'")
        .await;
    let path = format!("/api/staff/settings/staff/{id}");
    let ben_as = |active: bool| json!({"name": "Ben", "email": "ben@example.com", "role": "clerk", "active": active});
    assert_eq!(put(&kit, &path, &carla, ben_as(false)).await.0, OK);
    assert_eq!(me(&kit, &session).await, WHO, "old session");
    let body = json!({"password": NEW});
    assert_eq!(
        with_link(&kit, Method::POST, &link, body.clone()).await.0,
        GONE,
        "old link"
    );
    assert_eq!(sign_in(&kit, "ben@example.com", OLD, "").await.0, WHO);
    let emails = kit
        .count("select count(*) from email where kind = 'set_password'")
        .await;
    kit.at("2027-03-01 09:30:00");
    forgot(&kit, "ben@example.com").await;
    let after = kit
        .count("select count(*) from email where kind = 'set_password'")
        .await;
    assert_eq!(emails, after, "no new link either");
    // Switched on again: neither comes back to life.
    assert_eq!(put(&kit, &path, &carla, ben_as(true)).await.0, OK);
    assert_eq!(me(&kit, &session).await, WHO);
    assert_eq!(with_link(&kit, Method::POST, &link, body).await.0, GONE);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_former_clerk_cannot_finish_a_request_later(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let ben_ = ben(&kit).await;
    let admin = kit.admin.clone();
    // The end of the form arrives after the account was switched off.
    let form = futures_util::stream::once(async move {
        sqlx::query("update staff set switched_off_at = '2027-03-01T01:00:00Z' where name = 'Ben'")
            .execute(&admin)
            .await
            .expect("switched off");
        let form = json!({"old_password": OLD, "new_password": NEW});
        Ok::<_, std::io::Error>(form.to_string())
    });
    let request = kit
        .request(Method::POST, "/api/staff/password", &ben_, Uuid::now_v7())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from_stream(form));
    let answer = kit.answer(request.expect("request")).await;
    assert_eq!(answer.status(), WHO);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_stolen_session(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let session = ben(&kit).await;
    let As::Staff(token) = &session else {
        panic!("a session")
    };
    // One token in 16 ends with an A already.
    let other = if token.ends_with('A') { 'E' } else { 'A' };
    let changed = As::Staff(format!("{}{other}", &token[..token.len() - 1]));
    let hashed = As::Staff(auth::as_text(&auth::hash(token)));
    for forged in [
        changed,
        hashed,
        As::Staff(String::new()),
        As::Staff("x".into()),
    ] {
        assert_eq!(me(&kit, &forged).await, WHO);
    }
    assert_eq!(
        kit.post("/api/staff/sign-out", &session, Value::Null)
            .await
            .0,
        DONE
    );
    assert_eq!(me(&kit, &session).await, WHO, "ended on the server");
    // The right password without the second step gives no session at all.
    let (status, _, nothing) = sign_in(&kit, "carla@example.com", OLD, "").await;
    assert_eq!(status, WHO);
    assert_eq!(me(&kit, &nothing).await, WHO);
    assert_eq!(kit.count("select count(*) from session").await, 0);
}

/// Ben changes his password because he thinks that somebody has his session. That one ends, and he goes on working.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_stolen_session_ends_with_a_new_password(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let stolen = ben(&kit).await;
    kit.at("2027-03-01 09:30:00");
    let (status, session) = change(&kit, &stolen, OLD, NEW).await;
    assert_eq!(status, DONE);
    assert_eq!(me(&kit, &stolen).await, WHO, "the cookie of before");
    assert_eq!(me(&kit, &session).await, OK, "the cookie of the answer");
    // It is still the session of 9 AM, so it ends 12 hours after that.
    let began = "select count(*) from session where signed_in_at = '2027-03-01T01:00:00Z'";
    assert_eq!(kit.count(began).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_17_strong_sign_in(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    let session = ben(&kit).await;
    let As::Staff(token) = &session else {
        panic!("a session")
    };
    // Neither the password nor the cookie nor the authenticator secret can be read in the database.
    let all: Vec<String> = sqlx::query_scalar(
        "select s::text from staff s union all select x::text from session x union all select r::text from request r",
    )
    .fetch_all(&kit.admin)
    .await
    .expect("rows");
    let all = all.join("\n");
    let secret = totp.secret().as_bytes().iter().map(|b| format!("{b:02x}"));
    for readable in [OLD.to_owned(), token.clone(), secret.collect::<String>()] {
        assert!(!all.contains(&readable));
    }
    assert_eq!(all.matches("$argon2id$").count(), 3);

    // Old and reused codes. 30 seconds earlier and later are fine, because clocks differ.
    kit.at("2027-03-03 12:00:00");
    let code = shown(&kit, &totp);
    kit.at("2027-03-03 12:01:00");
    let (status, ..) = sign_in(&kit, "carla@example.com", OLD, &code).await;
    assert_eq!(status, WHO, "a code from a minute ago");
    kit.at("2027-03-03 12:00:30");
    let (status, _, carla) = sign_in(&kit, "carla@example.com", OLD, &code).await;
    assert_eq!(status, OK);
    let with_code = |code: String| {
        let request = kit
            .request(
                Method::POST,
                "/api/staff/settings/staff/1/invite",
                &carla,
                Uuid::now_v7(),
            )
            .header("second-step", code)
            .body(Body::empty());
        let kit = &kit;
        async move { read(kit.answer(request.expect("request")).await).await }
    };
    let (status, body) = with_code(code).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (NO, Some("code_needed")),
        "used to sign in"
    );
    let fresh = shown(&kit, &totp);
    assert_eq!(with_code(fresh.clone()).await.0, OK);
    for _ in 0..6 {
        // Clicking twice is not guessing, so this never locks.
        assert_eq!(
            with_code(fresh.clone()).await.0,
            NO,
            "each code counts once"
        );
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_17_codes_cannot_be_guessed_with_a_stolen_session(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    let carla = kit.sign_in("Carla").await;
    let mut answers = Vec::new();
    for _ in 0..5 {
        let request = kit
            .request(
                Method::POST,
                "/api/staff/settings/staff/1/invite",
                &carla,
                Uuid::now_v7(),
            )
            .header("second-step", "000000")
            .body(Body::empty());
        answers.push(kit.answer(request.expect("request")).await.status());
    }
    assert_eq!(answers, [NO, NO, NO, NO, LOCKED]);
    // The thief knows the password too, and that does not start the count anew.
    let body = json!({"old_password": OLD, "new_password": NEW});
    let (status, _) = kit.post("/api/staff/password", &carla, body).await;
    assert_eq!(status, LOCKED);
    // Carla can still sign in, and that ends the session of the thief.
    let (status, ..) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &totp)).await;
    assert_eq!(status, OK);
    assert_eq!(me(&kit, &carla).await, WHO);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_guess_password_does_not_stop_the_owner_at_work(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    let carla = kit.sign_in_with_codes("Carla").await;
    for _ in 0..6 {
        sign_in(&kit, "carla@example.com", "wrong wrong wrong", "").await;
    }
    let (status, ..) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &totp)).await;
    assert_eq!(status, LOCKED);
    let id = kit
        .count("select id::bigint from staff where name = 'Ben'")
        .await;
    let off = json!({"name": "Ben", "email": "ben@example.com", "role": "clerk", "active": false});
    let path = format!("/api/staff/settings/staff/{id}");
    assert_eq!(put(&kit, &path, &carla, off).await.0, OK);
    // Her reset link opens the lock.
    forgot(&kit, "carla@example.com").await;
    let token = mailed(&kit, "carla@example.com").await;
    let body = json!({"password": NEW, "code": shown(&kit, &totp)});
    assert_eq!(with_link(&kit, Method::POST, &token, body).await.0, OK);
    kit.at("2027-03-01 09:01:00");
    let (status, ..) = sign_in(&kit, "carla@example.com", NEW, &shown(&kit, &totp)).await;
    assert_eq!(status, OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_mailbox_cannot_be_filled(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let many = (0..12).map(|_| forgot(&kit, "ben@example.com"));
    futures_util::future::join_all(many).await;
    assert_eq!(kit.count("select count(*) from email").await, 1);
    for minute in 1..20 {
        kit.at(&format!("2027-03-01 09:{minute:02}:00"));
        forgot(&kit, "ben@example.com").await;
    }
    assert_eq!(kit.count("select count(*) from email").await, 3);
    kit.at("2027-03-01 10:00:00");
    forgot(&kit, "ben@example.com").await;
    assert_eq!(kit.count("select count(*) from email").await, 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_payment_account_needs_a_fresh_code(db: PgPool) {
    let (kit, _) = staffed(db).await;
    // The guard of payment accounts is the same as here: `Who::OwnerWithCode`. The list of rights says so.
    let path = "/api/staff/settings/staff/1/invite";
    let (status, body) = kit.post(path, &kit.sign_in("Ben").await, Value::Null).await;
    assert_eq!((status, body["code"].as_str()), (NO, Some("not_allowed")));
    let (status, body) = kit
        .post(path, &kit.sign_in("Carla").await, Value::Null)
        .await;
    assert_eq!((status, body["code"].as_str()), (NO, Some("code_needed")));
    assert_eq!(kit.count("select count(*) from email").await, 0);
    let carla = kit.sign_in_with_codes("Carla").await;
    assert_eq!(kit.post(path, &carla, Value::Null).await.0, OK);
    // While the setup is not finished no code is asked for.
    sqlx::query("update venue set opened_at = null")
        .execute(&kit.admin)
        .await
        .expect("closed");
    assert_eq!(
        kit.post(path, &kit.sign_in("Carla").await, Value::Null)
            .await
            .0,
        OK
    );
    // From the first other venue on it is, also if the first one never opens.
    sqlx::query("insert into other_venue values ('venue_north', 'https://north.example')")
        .execute(&kit.admin)
        .await
        .expect("another venue");
    let (status, body) = kit
        .post(path, &kit.sign_in("Carla").await, Value::Null)
        .await;
    assert_eq!((status, body["code"].as_str()), (NO, Some("code_needed")));
}

/// The only owner lost phone and codes. A former owner, and a clerk who was made an owner and never set up the app, are
/// still in the list.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_65_owners_who_cannot_sign_in_are_not_in_the_way(db: PgPool) {
    let kit = Kit::venue(db).await;
    let run = async |sql: &'static str| {
        sqlx::query(sql).execute(&kit.admin).await.expect(sql);
    };
    run("insert into staff (name, email, email_key, role, password_hash, totp_secret, created_at, switched_off_at) values
         ('Gone', 'gone@example.com', 'gone@example.com', 'owner', 'x', '\\x01', now(), now()),
         ('Late', 'late@example.com', 'late@example.com', 'owner', 'x', null, now(), null)")
    .await;
    run("update staff set password_hash = 'x', totp_secret = '\\x01' where name = 'Carla'").await;
    let refused = first_owner(&kit.app, "Carla", "carla@example.com").await;
    assert_eq!(refused.expect_err("refused").code, "owner_exists");
    run("update staff set password_hash = null, totp_secret = null where name = 'Carla'").await;
    for (name, email) in [("Late", "late@example.com"), ("Carla", "carla@example.com")] {
        let link = first_owner(&kit.app, name, email).await;
        link.expect("a link");
    }
    let each = "select count(distinct s.name) from staff s join staff_link l on l.staff_id = s.id
                where s.name in ('Carla', 'Late') and s.email_key = lower(s.name) || '@example.com'";
    assert_eq!(kit.count(each).await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_owner_sets_up_the_empty_system(db: PgPool) {
    let kit = Kit::empty(db).await;
    let first = first_owner(&kit.app, "Carla", "carla@example.com").await;
    let lost = first.expect("a link");
    let link = first_owner(&kit.app, "Carla", "carla@example.com").await;
    let link = link.expect("a new link while nobody has set a password");
    let token = |link: &str| link.split_once('#').expect("a token").1.to_owned();
    assert_eq!(
        with_link(&kit, Method::GET, &token(&lost), Value::Null)
            .await
            .0,
        GONE
    );
    // The name or the email was typed wrong, and is put right.
    let wrong = first_owner(&kit.app, "Karla", "karla@example.com").await;
    let (wrong, right) = (wrong.expect("another owner"), link);
    assert_eq!(
        with_link(&kit, Method::GET, &token(&right), Value::Null)
            .await
            .0,
        GONE
    );
    let link = first_owner(&kit.app, "Carla", "carla@example.com").await;
    let link = link.expect("the right owner");
    assert_ne!(link, wrong);
    assert_eq!(kit.count("select count(*) from staff").await, 1);
    let (_, info) = with_link(&kit, Method::GET, &token(&link), Value::Null).await;
    let key = info["authenticator"]["key"].as_str().expect("a key");
    let secret = totp_rs::Secret::try_from_base32(key).expect("base32");
    let app = totp_rs::Builder::new()
        .with_secret(secret)
        .build()
        .expect("app");
    let body = json!({"password": OLD, "code": shown(&kit, &app)});
    assert_eq!(
        with_link(&kit, Method::POST, &token(&link), body).await.0,
        OK
    );
    let again = first_owner(&kit.app, "Carla", "carla@example.com").await;
    assert_eq!(again.expect_err("refused").code, "owner_exists");
    kit.at("2027-03-01 09:01");
    let (status, body, _) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &app)).await;
    assert_eq!(status, OK);
    let steps = json!([
        "venue",
        "certificate",
        "courts",
        "opening_hours",
        "prices",
        "accounts",
        "staff"
    ]);
    assert_eq!(body["setup_missing"], steps);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_wrong_key_is_noticed_and_a_new_one_takes_over(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    check_settings(&kit.app).await.expect("the right key");
    let set = |key: Option<String>, before: Option<String>| {
        let mut settings = (*kit.app.settings).clone();
        settings.secret_key = key.unwrap_or(settings.secret_key);
        settings.secret_key_before = before;
        crate::App {
            settings: std::sync::Arc::new(settings),
            ..kit.app.clone()
        }
    };
    let old = kit.app.settings.secret_key.clone();
    let new = "B".repeat(42) + "A=";
    for (key, before) in [
        ("short".to_owned(), None),
        (new.clone(), None),
        (new.clone(), Some(new.clone())),
    ] {
        let refused = check_settings(&set(Some(key.clone()), before)).await;
        let words = refused.expect_err("stops").to_string();
        assert!(
            words.contains("SECRET_KEY") && !words.contains(&key),
            "{words}"
        );
    }
    check_settings(&set(Some(new.clone()), Some(old)))
        .await
        .expect("sealed anew");
    let app = set(Some(new), None);
    check_settings(&app)
        .await
        .expect("the new key is enough now");
    let kit = kit.with(|a| *a = app);
    let (status, ..) = sign_in(&kit, "carla@example.com", OLD, &shown(&kit, &totp)).await;
    assert_eq!(status, OK);
    let kit = kit.with(|app| {
        let mut settings = (*app.settings).clone();
        settings.public_url = "https://courts.example/".into();
        app.settings = std::sync::Arc::new(settings);
    });
    assert!(check_settings(&kit.app).await.is_err());
}

/// A request from this address, with nothing in it.
fn from(kit: &Kit, method: Method, path: &str, address: &str) -> Request<Body> {
    let mut request = kit
        .request(method, path, &As::Player, Uuid::now_v7())
        .body(Body::empty())
        .expect("request");
    let address = address.parse().expect("header");
    request.headers_mut().insert("x-real-ip", address);
    request
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_each_limit_passed_by_one(db: PgPool) {
    let kit = Kit::venue(db).await;
    let kit = kit.with(|app| app.limits = std::sync::Arc::new(Limits::new(&app.clock, 1)));
    const TOO_MANY: StatusCode = StatusCode::TOO_MANY_REQUESTS;
    for (method, path, limit, then) in [
        (
            Method::POST,
            "/api/staff/sign-in",
            20,
            "2027-03-01 09:01:00",
        ),
        (Method::POST, "/api/bookings", 10, "2027-03-01 09:11:00"),
        (
            Method::POST,
            "/api/booking/proof",
            10,
            "2027-03-01 09:21:00",
        ),
        (Method::GET, "/about", 600, "2027-03-01 09:22:00"),
    ] {
        for n in 0..limit {
            let answer = kit
                .answer(from(&kit, method.clone(), path, "203.0.113.7"))
                .await;
            assert_ne!(answer.status(), TOO_MANY, "{path} {n}");
        }
        let answer = kit
            .answer(from(&kit, method.clone(), path, "203.0.113.7"))
            .await;
        let wait = answer.headers().get(header::RETRY_AFTER).cloned();
        let wait: u32 = wait
            .expect("a time")
            .to_str()
            .expect("text")
            .parse()
            .expect("seconds");
        assert!((1..=61).contains(&wait), "{path} {wait}");
        let (status, body) = read(answer).await;
        assert_eq!(status, TOO_MANY, "{path}");
        assert_eq!(
            body,
            json!({"code": "too_many", "message": "Too many tries, wait a minute"})
        );
        // A normal visitor from somewhere else is not affected.
        let answer = kit
            .answer(from(&kit, method.clone(), path, "203.0.113.8"))
            .await;
        assert_ne!(answer.status(), TOO_MANY, "{path}");
        kit.at(then);
        let answer = kit.answer(from(&kit, method, path, "203.0.113.7")).await;
        assert_ne!(answer.status(), TOO_MANY, "{path} later");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_the_address_is_the_one_the_host_reports(db: PgPool) {
    let kit = Kit::venue(db).await;
    let address = |values: &[&str]| {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-forwarded-for", "198.51.100.1".parse().expect("header"));
        for value in values {
            headers.append("x-real-ip", value.parse().expect("header"));
        }
        super::client_address(&kit.app, &headers).map(|address| address.to_string())
    };
    assert_eq!(
        address(&[]),
        None,
        "a header that visitors can send counts for nothing"
    );
    assert_eq!(address(&["203.0.113.7"]).as_deref(), Some("203.0.113.7"));
    assert_eq!(
        address(&["198.51.100.1", "203.0.113.7"]).as_deref(),
        Some("203.0.113.7")
    );
    assert_eq!(
        address(&["::ffff:203.0.113.7"]).as_deref(),
        Some("203.0.113.7")
    );
    assert_eq!(
        address(&["2001:db8:1:2:3:4:5:6"]).as_deref(),
        Some("2001:db8:1:2::")
    );
    assert_eq!(address(&["nonsense"]), None);

    let mut settings = (*kit.app.settings).clone();
    settings.limit_factor = 50;
    assert_eq!(settings.times(false), 1, "never on the live site");
    settings.test_copy = true;
    assert_eq!(settings.times(false), 50);
}

/// The same request with every header that could name another address. The host's own one stands behind them.
fn disguised(mut request: Request<Body>, n: u8) -> Request<Body> {
    let headers = request.headers_mut();
    let host = headers.remove("x-real-ip").expect("what the host says");
    let made_up = format!("198.51.100.{n}");
    for name in [
        "x-forwarded-for",
        "x-client-ip",
        "true-client-ip",
        "cf-connecting-ip",
        "x-envoy-external-address",
        "x-real-ip",
    ] {
        headers.insert(name, made_up.parse().expect("header"));
    }
    let forwarded = format!("for={made_up}").parse().expect("header");
    headers.insert(header::FORWARDED, forwarded);
    headers.append("x-real-ip", host);
    request
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_a_header_of_a_visitor_never_changes_who_is_counted(db: PgPool) {
    let kit = Kit::venue(db).await;
    let kit = kit.with(|app| app.limits = std::sync::Arc::new(Limits::new(&app.clock, 1)));
    for (path, limit) in [
        ("/api/staff/sign-in", 20),
        ("/api/bookings", 10),
        ("/api/booking/proof", 10),
    ] {
        let send = |n| disguised(from(&kit, Method::POST, path, "203.0.113.7"), n);
        for n in 0..limit {
            let status = kit.answer(send(n)).await.status();
            assert_ne!(status, StatusCode::TOO_MANY_REQUESTS, "{path} {n}");
        }
        let status = kit.answer(send(limit)).await.status();
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}");
        // Naming somebody else's address uses up nothing of theirs.
        let theirs = from(&kit, Method::POST, path, "198.51.100.1");
        let status = kit.answer(theirs).await.status();
        assert_ne!(status, StatusCode::TOO_MANY_REQUESTS, "{path}");
    }
}

/// The count of unpaid holds goes by the same address: six for one connection.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_a_header_of_a_visitor_hides_no_unpaid_hold(db: PgPool) {
    let kit = Kit::venue(db).await;
    let mut answers = Vec::new();
    for n in 0..7 {
        let mut form = kit.ana(&[&format!("2027-03-03 {}:00", 10 + n)]);
        form["email"] = json!(format!("p{n}@example.com"));
        form["mobile"] = json!(format!("0918000000{n}"));
        let request = kit
            .request(Method::POST, "/api/bookings", &As::Player, Uuid::now_v7())
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(form.to_string()))
            .expect("request");
        answers.push(kit.answer(disguised(request, n)).await.status());
    }
    let mut expected = [OK; 7];
    expected[6] = StatusCode::TOO_MANY_REQUESTS;
    assert_eq!(answers, expected);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_20_headers_on_every_answer(db: PgPool) {
    let kit = Kit::venue(db).await;
    for path in [
        "/",
        "/booking",
        "/staff",
        "/assets/none.js",
        "/api/venue",
        "/api/nothing",
        "/healthz",
    ] {
        let answer = kit
            .answer(from(&kit, Method::GET, path, "203.0.113.7"))
            .await;
        let of = |name: &str| {
            let value = answer
                .headers()
                .get(name)
                .map(|v| v.to_str().expect("text"));
            value.unwrap_or_default().to_owned()
        };
        let policy = of("content-security-policy");
        assert!(policy.starts_with("default-src 'none'; script-src 'self'; style-src 'self';"));
        assert!(!policy.contains("unsafe") && !policy.contains("http") && !policy.contains('*'));
        assert!(policy.ends_with("frame-ancestors 'none'"), "{policy}");
        for (name, value) in [
            (
                "strict-transport-security",
                "max-age=31536000; includeSubDomains",
            ),
            ("x-content-type-options", "nosniff"),
            ("x-frame-options", "DENY"),
            ("referrer-policy", "no-referrer"),
            (
                "permissions-policy",
                "camera=(self), microphone=(), geolocation=(), payment=(), usb=()",
            ),
            ("cross-origin-opener-policy", "same-origin"),
            ("cross-origin-resource-policy", "same-origin"),
        ] {
            assert_eq!(of(name), value, "{path}");
        }
        assert!(of("x-request-id").parse::<Uuid>().is_ok());
        assert!(!of("cache-control").is_empty(), "{path}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn threat_listen_or_frame(db: PgPool) {
    let kit = Kit::venue(db).await;
    for (method, path) in [
        (Method::GET, "/book?day=2027-03-03"),
        (Method::POST, "/api/bookings"),
    ] {
        let mut request = from(&kit, method, path, "203.0.113.7");
        let plain = "http".parse().expect("header");
        request.headers_mut().insert("x-forwarded-proto", plain);
        // The address comes from our settings, not from what the visitor says.
        let host = "evil.example".parse().expect("header");
        request.headers_mut().insert(header::HOST, host);
        let answer = kit.answer(request).await;
        assert_eq!(answer.status(), StatusCode::PERMANENT_REDIRECT);
        let there = format!("https://courts.example{path}");
        assert_eq!(answer.headers()[header::LOCATION], there.as_str());
    }
    let answer = kit
        .answer(from(&kit, Method::GET, "/", "203.0.113.7"))
        .await;
    assert_eq!(answer.headers()["x-frame-options"], "DENY");
}

#[sqlx::test(migrations = "../../migrations")]
async fn refusals_have_one_form(db: PgPool) {
    let kit = Kit::venue(db).await;
    let post = |path: &'static str, body: &'static str, size: usize| {
        let mut request = from(&kit, Method::POST, path, "203.0.113.7");
        let json = "application/json".parse().expect("header");
        request.headers_mut().insert(header::CONTENT_TYPE, json);
        *request.body_mut() = Body::from(body.repeat(size));
        request
    };
    let sign_in = "/api/staff/sign-in";
    for (request, status, code) in [
        (
            from(&kit, Method::GET, "/api/nothing", "203.0.113.7"),
            404,
            "not_found",
        ),
        (
            from(&kit, Method::GET, sign_in, "203.0.113.7"),
            405,
            "not_found",
        ),
        (
            from(&kit, Method::POST, sign_in, "203.0.113.7"),
            400,
            "check_fields",
        ),
        (
            post(sign_in, "{\"email\": \"ana@example.com\", ", 1),
            400,
            "check_fields",
        ),
        (post(sign_in, "{\"email\": 5}", 1), 400, "check_fields"),
        (post(sign_in, " ", 64 * 1024 + 1), 413, "too_big"),
    ] {
        let (is, body) = read(kit.answer(request).await).await;
        assert_eq!(
            (is.as_u16(), body["code"].as_str()),
            (status, Some(code)),
            "{body}"
        );
        assert!(!body.to_string().contains("ana@example.com"));
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_panic_tells_nothing(db: PgPool) {
    use tower::ServiceExt;
    let kit = Kit::venue(db).await;
    async fn boom() -> &'static str {
        panic!("ana@example.com")
    }
    let inside = axum::Router::new().route("/api/boom", axum::routing::get(boom));
    let web = super::outside::around(&kit.app, inside).with_state(kit.app.clone());
    let answer = web
        .oneshot(from(&kit, Method::GET, "/api/boom", "203.0.113.7"))
        .await;
    let (status, body) = read(answer.expect("answer")).await;
    assert_eq!((status.as_u16(), &body["code"]), (500, &json!("wrong")));
    assert!(!body.to_string().contains("ana"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_19_an_invitation_lasts_three_days_and_works_once(db: PgPool) {
    let (kit, _) = staffed(db).await;
    let carla = kit.sign_in_with_codes("Carla").await;
    for (name, email) in [("Leo", "leo@example.com"), ("Ramon", "ramon@example.com")] {
        let form = json!({"name": name, "email": email, "role": "clerk", "active": true});
        let (status, _) = kit.post("/api/staff/settings/staff", &carla, form).await;
        assert_eq!(status, OK);
    }
    let leo = mailed(&kit, "leo@example.com").await;
    let ramon = mailed(&kit, "ramon@example.com").await;
    kit.at("2027-03-04 08:59:59");
    for expected in [OK, GONE] {
        let new = json!({"password": NEW});
        let (status, _) = with_link(&kit, Method::POST, &leo, new).await;
        assert_eq!(status, expected);
    }
    for (at, expected) in [("08:59:59", OK), ("09:00:00", GONE)] {
        kit.at(&format!("2027-03-04 {at}"));
        let (status, _) = with_link(&kit, Method::GET, &ramon, Value::Null).await;
        assert_eq!(status, expected, "{at}");
    }
}
