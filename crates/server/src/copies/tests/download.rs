//! Large work apart from everybody else, and the way of a download of everything through the storage of the copies.

use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, Uri};
use jiff::civil::date;

use super::super::archive::{NOT_IN_DOWNLOADS, next_month};
use super::super::{apart, round};
use super::*;

/// What was put into the storage: its address there, and what was said about it.
type Put = Arc<Mutex<Vec<(String, HeaderMap, Bytes)>>>;

/// A storage like Cloudflare's on this computer. It notes what is put there, and answers each time the same.
async fn storage(answer: StatusCode) -> (String, Put) {
    let put = Put::default();
    let book = put.clone();
    let take = async move |uri: Uri, headers: HeaderMap, body: Bytes| {
        let what = (uri.path().to_owned(), headers, body);
        book.lock().expect("book").push(what);
        (answer, [(header::ETAG, "\"made-up\"")])
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("port");
    let at = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, Router::new().fallback(take)).await });
    (at, put)
}

fn is_whole(zip: &[u8]) -> bool {
    let zip = zip::ZipArchive::new(Cursor::new(zip));
    zip.is_ok_and(|zip| zip.index_for_name("files/invoice-000001.pdf").is_some())
}

/// Railway ends an answer after 15 minutes, and a browser does not go on by itself. From the storage it fetches the file
/// for as long as it needs.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_everything_is_fetched_from_the_storage_with_a_link_for_an_hour(db: PgPool) {
    let (at, put) = storage(StatusCode::OK).await;
    let kit = Kit::venue(db).await.with(|app| {
        Arc::make_mut(&mut app.settings).copy_endpoint = at.clone();
        app.name = "venue_1".into();
    });
    sale(&kit, "2027-03-01").await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(&kit, &carla).await;
    let request = kit.request(Method::GET, EVERYTHING, &carla, Uuid::now_v7());
    let request = request.header(header::COOKIE, &pass).body(Body::empty());
    let answer = kit.answer(request.expect("request")).await;
    assert_eq!(answer.status(), StatusCode::SEE_OTHER);

    let link: Uri = answer.headers()[header::LOCATION]
        .to_str()
        .expect("text")
        .parse()
        .expect("an address");
    assert!(link.to_string().starts_with(&at), "{link}");
    let signed = link.query().expect("signed");
    assert!(signed.contains("X-Amz-Expires=3600"), "{signed}");
    assert!(signed.contains("X-Amz-Signature="), "{signed}");
    let put = put.lock().expect("book");
    let [(place, said, bytes)] = put.as_slice() else {
        panic!("one file, and not {}", put.len())
    };
    let here = "/made-up/venue_1/download/2027-03-01T0900/everything-2027-03-01.zip";
    assert_eq!((place.as_str(), link.path()), (here, here));
    assert_eq!(
        said[header::CONTENT_DISPOSITION],
        "attachment; filename=\"everything-2027-03-01.zip\""
    );
    assert!(is_whole(bytes));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_everything_comes_from_here_when_the_storage_refuses_it(db: PgPool) {
    let (at, put) = storage(StatusCode::FORBIDDEN).await;
    let kit = Kit::venue(db).await;
    let kit = kit.with(|app| Arc::make_mut(&mut app.settings).copy_endpoint = at);
    sale(&kit, "2027-03-01").await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(&kit, &carla).await;
    let (status, bytes) = everything(&kit, &carla, &pass).await;
    assert_eq!(status, StatusCode::OK);
    assert!(is_whole(&bytes), "from the first byte to the last");
    assert!(!put.lock().expect("book").is_empty(), "nobody asked it");
}

/// It is not encrypted there. So it goes with the next copy after four hours: an hour in which the link opens, and time
/// to fetch the rest.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_a_download_does_not_stay_in_the_storage(db: PgPool) {
    let outside = Outside::new(db).await;
    for period in ["2027-03-03T1304", "2027-03-03T1305"] {
        let at = outside.folder.path().join("download").join(period);
        std::fs::create_dir_all(&at).expect("folder");
        std::fs::write(at.join("everything.zip"), "made up").expect("file");
    }
    outside.make_at("2027-03-03 17:05").await;
    assert_eq!(outside.periods("download"), ["2027-03-03T1305"]);
}

/// A new column that could let somebody in has to be looked at: does it belong into redact.rs, or on this list?
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_every_column_that_could_hold_a_secret_is_known(db: PgPool) {
    let left_out: Vec<_> = NOT_IN_DOWNLOADS.map(str::to_owned).into();
    let suspect: Vec<String> = sqlx::query_scalar(
        "select table_name || '.' || column_name from information_schema.columns
         where table_schema = 'public' and table_name <> all($1) and table_name <> '_sqlx_migrations'
           and (column_name ~ 'secret|hash|token|password|link|key|code' or data_type in ('bytea', 'jsonb', 'ARRAY'))
           and table_name in (select relname from pg_class where relkind = 'r')
         order by 1 collate \"C\"",
    )
    .bind(left_out)
    .fetch_all(&db)
    .await
    .expect("columns");
    let known = [
        "activity_log.chain",
        "activity_log.new_value",
        "activity_log.old_value",
        "activity_log_start.chain_before",
        "block.court_ids",
        "booking.code",
        "booking.email_key",
        "booking.link_secret", // redacted
        "booking.mobile_key",
        "booking.old_links", // opens nothing any more
        "door_code.token",   // counts only in the hands of staff who are signed in
        "email.data",        // redacted where it holds a link
        "job_run.result",
        "payment.file_hash",
        "payment.picture_print",
        "payment.reference_key",
        "picture.bytes",
        "sales_document.content",
        "screenshot.bytes",
        "staff.email_key",
        "staff.password_hash", // redacted
        "staff.password_set_at",
        "staff.totp_secret", // encrypted with SECRET_KEY, which is not in the database
        "venue.branch_code",
    ];
    assert_eq!(suspect, known);
}

/// An entry of the log stays until a younger one can begin the chain. So the log can be older than what is kept.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_10_no_archive_of_a_month_that_would_be_deleted_at_once(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2014-05-05 10:00");
    entries(&kit, 1).await;
    for (today, first) in [
        (date(2015, 1, 1), date(2014, 5, 1)),
        (date(2026, 1, 1), date(2016, 1, 1)),
    ] {
        let next = next_month(&kit.app, today).await.expect("a month");
        assert_eq!(next, Some(first), "{today}");
    }
}

/// Tests run on a single thread, like a server with one processor. This work keeps its thread, as packing does, until
/// somebody else had a turn.
#[tokio::test]
async fn large_work_has_a_thread_of_its_own() {
    let (turn, had) = std::sync::mpsc::channel();
    let limit = Duration::from_secs(5);
    let work = apart(limit, async move { Ok(had.recv_timeout(limit).is_ok()) });
    let others = async move {
        tokio::time::sleep(Duration::from_millis(10)).await;
        turn.send(())
    };
    let (went_on, sent) = tokio::join!(work, others);
    assert!(went_on.expect("the work"), "nobody else had a turn");
    sent.expect("sent");
}

/// Here pg_dump waits for a table that somebody has locked. The round after that one finds everything free.
#[sqlx::test(migrations = "../../migrations")]
async fn a_round_of_copies_that_was_given_up_holds_nothing(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    kit.at("2027-03-03 17:05");
    let mut table = kit.admin.begin().await.expect("begin");
    sqlx::query("lock table screenshot in access exclusive mode")
        .execute(&mut *table)
        .await
        .expect("locked");
    let app = kit.app.clone();
    let given_up = apart(Duration::from_secs(2), async move { round(&app).await }).await;
    assert!(given_up.is_err(), "pg_dump did not wait for the table");
    table.rollback().await.expect("open again");

    let hourly = "select count(*) from copy_made where kind = 'hourly'";
    let next = async {
        while kit.count(hourly).await == 0 {
            make(&kit.app).await.expect("copies");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let next = tokio::time::timeout(Duration::from_secs(20), next).await;
    assert!(next.is_ok(), "the lock stays with the round that is over");
    assert_eq!(outside.periods(HOURLY), ["2027-03-03T1705"]);
}
