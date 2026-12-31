//! Security re-check of L9 after pull request 166. Attacks, never merged.

use super::*;

const LIST: &str = "/api/staff/downloads/discounts.csv?from=2027-03-01&to=2027-03-03";

/// The list of discounts, asked for with this code.
async fn list_with(
    kit: &Kit,
    method: Method,
    path: &str,
    who: &As,
    code: &str,
) -> (StatusCode, Value) {
    let request = kit.request(method, path, who, Uuid::now_v7());
    let request = if code.is_empty() {
        request
    } else {
        request.header("second-step", code)
    };
    let answer = kit
        .answer(request.body(Body::empty()).expect("request"))
        .await;
    if answer.status() != OK {
        assert_eq!(answer.headers()[header::CACHE_CONTROL], "no-store");
    }
    read(answer).await
}

/// Security re-check of L9 after pull request 166. Never merged.
#[sqlx::test(migrations = "../../migrations")]
async fn recheck_l9_the_list_of_discounts_needs_a_fresh_code(db: PgPool) {
    let (kit, totp) = staffed(db).await;
    // A second owner with an authenticator app and backup codes.
    sqlx::query("update staff set role = 'owner' where name = 'Mia'")
        .execute(&kit.admin)
        .await
        .expect("owner");
    let mia_id = kit
        .count("select id::bigint from staff where name = 'Mia'")
        .await;
    let mia_id = i32::try_from(mia_id).expect("id");
    let sealed = codes::new_secret(&kit.app, mia_id).expect("sealed");
    sqlx::query("update staff set totp_secret = $2 where id = $1")
        .bind(mia_id)
        .bind(&sealed)
        .execute(&kit.admin)
        .await
        .expect("secret");
    let of_mia = codes::authenticator(&kit.app, mia_id, &sealed, None).expect("app");
    let mut c = kit.app.db.acquire().await.expect("connection");
    let backup_of_mia = codes::new_backup_codes(&mut c, mia_id)
        .await
        .expect("codes");
    drop(c);

    // Carla signs in with the code of 9:00:00, and somebody copies her cookie.
    let first = shown(&kit, &totp);
    let (status, _, stolen) = sign_in(&kit, "carla@example.com", OLD, &first).await;
    assert_eq!(status, OK);
    let no = async |what: &str, method: Method, path: &str, code: &str| {
        let (status, answer) = list_with(&kit, method, path, &stolen, code).await;
        println!("{what}: {status} {}", answer["code"]);
        assert_ne!(status, OK, "{what}");
        assert!(status.is_client_error(), "{what}: {status}");
    };
    let get = || Method::GET;
    no("no code", get(), LIST, "").await;
    no("the code of the sign-in", get(), LIST, &first).await;
    no(
        "the code of another owner",
        get(),
        LIST,
        &shown(&kit, &of_mia),
    )
    .await;
    no(
        "a backup code of another owner",
        get(),
        LIST,
        &backup_of_mia[0],
    )
    .await;
    no(
        "a code in the address",
        get(),
        &format!("{LIST}&second-step={first}"),
        "",
    )
    .await;
    no(
        "a slash at the end",
        get(),
        "/api/staff/downloads/discounts.csv/?from=2027-03-01&to=2027-03-03",
        "",
    )
    .await;
    no(
        "two slashes",
        get(),
        "/api/staff//downloads/discounts.csv?from=2027-03-01&to=2027-03-03",
        "",
    )
    .await;
    no(
        "a hidden letter",
        get(),
        "/api/staff/downloads/%64iscounts.csv?from=2027-03-01&to=2027-03-03",
        "",
    )
    .await;
    no(
        "capital letters",
        get(),
        "/api/staff/downloads/Discounts.csv?from=2027-03-01&to=2027-03-03",
        "",
    )
    .await;
    no(
        "a way around",
        get(),
        "/api/staff/downloads/sales.csv/../discounts.csv?from=2027-03-01&to=2027-03-03",
        "",
    )
    .await;
    no("only the head", Method::HEAD, LIST, "").await;
    no("a form", Method::POST, LIST, "").await;
    // The two wrong codes above count: one tries again until the lock.
    let mut last = NO;
    for _ in 0..5 {
        last = list_with(&kit, Method::GET, LIST, &stolen, "000000")
            .await
            .0;
    }
    assert_eq!(last, LOCKED, "five wrong codes lock");

    // A quarter of an hour later Carla herself types a fresh one, eight times at the same moment.
    kit.at("2027-03-01 09:16:00");
    let fresh = shown(&kit, &totp);
    let all = (0..8).map(|_| list_with(&kit, Method::GET, LIST, &stolen, &fresh));
    let all: Vec<_> = futures_util::future::join_all(all).await;
    let opened = all.iter().filter(|(status, _)| *status == OK).count();
    assert_eq!(opened, 1, "one code opens the list once: {all:?}");
    let after = list_with(&kit, Method::GET, LIST, &stolen, "").await.0;
    assert_eq!(after, NO, "the list stays open for nobody");
    // A clerk with the code of an owner.
    kit.at("2027-03-01 09:17:00");
    let ben = ben(&kit).await;
    let (status, answer) = list_with(&kit, Method::GET, LIST, &ben, &shown(&kit, &totp)).await;
    assert_eq!((status, &answer["code"]), (NO, &json!("not_allowed")));
    // What the log says about the download.
    let noted = kit
        .count("select count(*) from activity_log where action like '%download%' or action like '%discount%'")
        .await;
    println!("entries in the log about the download: {noted}");
}
