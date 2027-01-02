//! Large work apart from everybody else, and the way of a download of everything through a bucket of its own.

use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, Uri};
use jiff::civil::date;
use tokio::sync::watch;

use super::super::archive::{NOT_IN_DOWNLOADS, next_month};
use super::super::store::{Growing, Store};
use super::super::{apart, round};
use super::*;
use crate::config::Settings;

/// What the storage was asked, such as "PUT /bucket/file", and what came with it.
type Asked = Arc<Mutex<Vec<(String, HeaderMap, Bytes)>>>;

/// A storage like Cloudflare's on this computer. It notes what it is asked, and answers each time the same, after a while.
async fn storage(answer: StatusCode, after: Duration) -> (String, Asked) {
    let asked = Asked::default();
    let book = asked.clone();
    let take = async move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
        tokio::time::sleep(after).await;
        let what = (format!("{method} {uri}"), headers, body);
        book.lock().expect("book").push(what);
        (answer, [(header::ETAG, "\"made-up\"")])
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("port");
    let at = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, Router::new().fallback(take)).await });
    (at, asked)
}

fn lends(settings: &mut Settings, at: &str) {
    settings.copy_endpoint = at.into();
    settings.download_bucket = Some("made-up-downloads".into());
    settings.download_key_id = Some("made-up".into());
    settings.download_key_secret = Some("made-up".into());
}

fn is_whole(zip: &[u8]) -> bool {
    let zip = zip::ZipArchive::new(Cursor::new(zip));
    zip.is_ok_and(|zip| zip.index_for_name("files/invoice-000001.pdf").is_some())
}

/// Railway ends an answer after 15 minutes, and a browser does not go on by itself. From the storage it fetches the file
/// for as long as it needs.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_everything_is_fetched_from_the_storage_with_a_link_for_an_hour(db: PgPool) {
    let (at, put) = storage(StatusCode::OK, Duration::ZERO).await;
    let kit = Kit::venue(db).await.with(|app| {
        lends(Arc::make_mut(&mut app.settings), &at);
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
    let here = "/made-up-downloads/venue_1/download/2027-03-01T0900/everything-2027-03-01.zip";
    assert_eq!(link.path(), here);
    assert_eq!(*place, format!("PUT {here}"));
    assert_eq!(
        said[header::CONTENT_DISPOSITION],
        "attachment; filename=\"everything-2027-03-01.zip\""
    );
    assert!(is_whole(bytes));
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_everything_comes_from_here_when_the_storage_refuses_it(db: PgPool) {
    let (at, put) = storage(StatusCode::FORBIDDEN, Duration::ZERO).await;
    let kit = Kit::venue(db).await;
    let kit = kit.with(|app| lends(Arc::make_mut(&mut app.settings), &at));
    sale(&kit, "2027-03-01").await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(&kit, &carla).await;
    let (status, bytes) = everything(&kit, &carla, &pass).await;
    assert_eq!(status, StatusCode::OK);
    assert!(is_whole(&bytes), "from the first byte to the last");
    assert!(!put.lock().expect("book").is_empty(), "nobody asked it");
}

/// The computer in the Philippines has a key that reads the whole bucket of the copies. It may only ever see sealed files.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_a_download_never_lies_beside_the_copies(db: PgPool) {
    let (at, asked) = storage(StatusCode::OK, Duration::ZERO).await;
    let mut kit = Kit::venue(db).await;
    Arc::make_mut(&mut kit.app.settings).copy_endpoint = at.clone();
    let (_writer, from) = growing(b"made up");
    let lent = Store::lend(&kit.app, ("now", "x.zip"), from, LIMIT).await;
    assert!(matches!(lent, Ok(None)));
    assert!(asked.lock().expect("book").is_empty());

    let settings = Arc::make_mut(&mut kit.app.settings);
    lends(settings, &at);
    assert!(matches!(
        settings.downloads(),
        Ok(Some(["made-up-downloads", ..]))
    ));
    settings.download_bucket = Some(settings.copy_bucket.clone());
    assert!(settings.downloads().is_err(), "the bucket of the copies");
    settings.download_bucket = Some(String::new());
    assert!(settings.downloads().is_err(), "a key without a bucket");
}

const LIMIT: Duration = Duration::from_secs(30);

/// A file with this in it that can still grow.
fn growing(begins: &[u8]) -> ((std::fs::File, watch::Sender<bool>), Growing) {
    let file = tempfile::NamedTempFile::new().expect("file");
    let (grown, whole) = watch::channel(false);
    let from = Growing {
        file: file.reopen().expect("file"),
        whole,
    };
    let mut file = file.into_file();
    file.write_all(begins).expect("written");
    ((file, grown), from)
}

/// Packing takes more than a minute after five years. The storage gets the file meanwhile, and never half of it.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_everything_is_sent_while_it_is_being_written(db: PgPool) {
    let (at, asked) = storage(StatusCode::OK, Duration::ZERO).await;
    let kit = Kit::venue(db).await;
    let app = kit
        .with(|app| lends(Arc::make_mut(&mut app.settings), &at))
        .app;
    let lend = |from| Store::lend(&app, ("now", "x.zip"), from, LIMIT);

    let ((mut file, grown), from) = growing(b"first, ");
    let rest = async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        file.write_all(b"second").expect("written");
        grown.send_replace(true);
    };
    let (lent, ()) = tokio::join!(lend(from), rest);
    assert!(matches!(lent, Ok(Some(_))));
    let put = std::mem::take(&mut *asked.lock().expect("book"));
    assert_eq!(put.len(), 1);
    assert_eq!(put[0].2, "first, second");

    let (writer, from) = growing(b"half");
    drop(writer);
    assert!(lend(from).await.is_err(), "its writer gave up");
    let book = std::mem::take(&mut *asked.lock().expect("book"));
    assert!(!book.iter().any(|(what, ..)| what.starts_with("PUT")));

    // This storage does not know how to take a file in parts. What counts is that it was asked before the end was there.
    let (_writer, from) = growing(&vec![7; 11 * 1024 * 1024]);
    assert!(lend(from).await.is_err());
    let book = asked.lock().expect("book");
    assert!(book.iter().any(|(what, ..)| what.contains("?uploads")));
}

/// The time can run out while the storage is putting the last part into place. Then the file is there, and nobody has its
/// link.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_a_download_that_gets_there_too_late_is_deleted(db: PgPool) {
    let (at, asked) = storage(StatusCode::OK, Duration::from_millis(600)).await;
    let kit = Kit::venue(db).await;
    let app = kit
        .with(|app| lends(Arc::make_mut(&mut app.settings), &at))
        .app;
    let ((_file, grown), from) = growing(b"made up");
    grown.send_replace(true);
    let lent = Store::lend(&app, ("now", "x.zip"), from, Duration::from_millis(200)).await;
    assert!(lent.is_err());
    let both = async {
        while asked.lock().expect("book").len() < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(LIMIT, both).await.expect("deleted");
    let book = asked.lock().expect("book");
    assert_eq!(book[0].0, "PUT /made-up-downloads/download/now/x.zip");
    let (what, _, names) = &book[1];
    assert!(what.contains("?delete"), "{what}");
    assert!(String::from_utf8_lossy(names).contains("<Key>download/now/x.zip</Key>"));
}

/// It is not encrypted there. So it goes after four hours, an hour in which the link opens and time to fetch the rest,
/// also while no copy can be made.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_a_download_does_not_stay_in_the_storage(db: PgPool) {
    let mut outside = Outside::new(db).await;
    let settings = Arc::make_mut(&mut outside.kit.app.settings);
    let at = settings.copy_endpoint.clone();
    lends(settings, &at);
    for period in ["2027-03-03T1304", "2027-03-03T1305"] {
        let at = outside.folder.path().join("download").join(period);
        std::fs::create_dir_all(&at).expect("folder");
        std::fs::write(at.join("everything.zip"), "made up").expect("file");
    }
    // A file where the folder of the copies would be.
    std::fs::write(outside.folder.path().join(HOURLY), "").expect("file");
    outside.kit.at("2027-03-03 17:05");
    assert!(make(&outside.kit.app).await.is_err(), "no copy was made");
    assert_eq!(outside.periods("download"), ["2027-03-03T1305"]);
}

/// A new column that could let somebody in has to be looked at: does it belong into redact.rs, or on this list?
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_every_column_that_could_hold_a_secret_is_known(db: PgPool) {
    let left_out: Vec<_> = NOT_IN_DOWNLOADS.map(str::to_owned).into();
    let mut suspect: Vec<String> = sqlx::query_scalar(
        "select table_name || '.' || column_name from information_schema.columns
         where table_schema = 'public' and table_name <> all($1) and table_name <> '_sqlx_migrations'
           and (column_name ~ 'secret|hash|token|password|link|key|code' or data_type in ('bytea', 'jsonb', 'ARRAY'))
           and table_name in (select relname from pg_class where relkind = 'r')",
    )
    .bind(left_out)
    .fetch_all(&db)
    .await
    .expect("columns");
    suspect.sort();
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
        "booking.old_links", // redacted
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
