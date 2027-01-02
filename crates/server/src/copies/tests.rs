mod download;

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use jiff::SignedDuration;
use papers::{Buyer, Line, Money, Paper, PaperKind, Seller};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use uuid::Uuid;

use super::check::{self, What, compare};
use super::restored::{Seen, after_restore};
use super::{HOURLY, NIGHTLY, TAX_ARCHIVE, late, make};
use crate::activity::{self, By, Entry};
use crate::mail::{self, Letter};
use crate::observe::tests::{heard, watcher_for};
use crate::testkit::{As, Kit, manila, written_in};
use crate::venues::tests::{Two, twins};

/// The test venue with a folder of its own as the storage outside, and the owner's key.
struct Outside {
    kit: Kit,
    folder: TempDir,
    key: age::pq::Identity,
    /// What the watcher has heard.
    told: Arc<Mutex<Vec<String>>>,
}

impl Outside {
    async fn new(db: PgPool) -> Self {
        let mut kit = Kit::venue(db).await;
        let told = watcher_for(&mut kit).await; // one that answers, or each copy tries again for 6 seconds
        let folder = tempfile::tempdir().expect("folder");
        let key = age::pq::Identity::generate();
        let settings = Arc::make_mut(&mut kit.app.settings);
        settings.copy_endpoint = format!("file://{}", folder.path().display());
        settings.copy_public_key = key.to_public();
        Self {
            kit,
            folder,
            key,
            told,
        }
    }

    async fn make_at(&self, time: &str) {
        self.kit.at(time);
        make(&self.kit.app).await.expect("copies");
    }

    fn periods(&self, kind: &str) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(self.folder.path().join(kind))
            .expect("folder")
            .filter_map(|entry| {
                let path = entry.expect("entry").path();
                // Deleting an object leaves an empty folder on a disk; in a bucket there are no folders.
                let full = std::fs::read_dir(&path).expect("folder").next().is_some();
                full.then(|| {
                    path.file_name()
                        .expect("name")
                        .to_string_lossy()
                        .into_owned()
                })
            })
            .collect();
        names.sort();
        names
    }

    fn about(&self, copy: &str) -> Value {
        let text = std::fs::read(self.folder.path().join(copy).join("about.json"));
        serde_json::from_slice(&text.expect("about.json")).expect("json")
    }

    fn file(&self, copy: &str, name: &str) -> PathBuf {
        let folder = self.folder.path().join(copy);
        std::fs::read_dir(folder)
            .expect("folder")
            .map(|entry| entry.expect("entry").path())
            .find(|p| p.to_string_lossy().ends_with(name))
            .expect("file")
    }

    fn open(&self, path: &Path) -> Vec<u8> {
        age::decrypt(&self.key, &std::fs::read(path).expect("file"))
            .expect("the owner's key opens it")
    }

    /// All that the copies still say, opened with the owner's key and unpacked.
    fn readable(&self) -> String {
        let mut said = Vec::new();
        for path in files(self.folder.path()) {
            if path.extension().is_none_or(|e| e != "age") {
                said.extend(std::fs::read(&path).expect("file"));
                continue;
            }
            let bytes = self.open(&path);
            if bytes.starts_with(b"PGDMP") {
                said.extend(as_sql(&bytes));
            } else if bytes.starts_with(b"PK") {
                let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
                for i in 0..zip.len() {
                    let mut file = zip.by_index(i).expect("file");
                    file.read_to_end(&mut said).expect("read");
                }
            } else {
                said.extend(bytes);
            }
        }
        String::from_utf8_lossy(&said).into_owned()
    }
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).expect("folder");
    entries
        .map(|entry| entry.expect("entry").path())
        .flat_map(|path| match path.is_dir() {
            true => files(&path),
            false => vec![path],
        })
        .collect()
}

/// A copy of the database as the commands that would fill an empty one. In the file itself the rows are packed.
fn as_sql(dump: &[u8]) -> Vec<u8> {
    let mut file = tempfile::NamedTempFile::new().expect("file");
    file.write_all(dump).expect("written");
    let made = Command::new("pg_restore")
        .arg("--file=-")
        .arg(file.path())
        .output()
        .expect("pg_restore");
    assert!(made.status.success());
    made.stdout
}

/// Ana's booking for 7 PM, approved, with invoice 1 and its PDF.
async fn sale(kit: &Kit, day: &str) {
    let sql = format!(
        "insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key, court_id,
           starts_at, ends_at, play_day, listed, before_vat, discount, vat, total, made_at)
         values ('00000000-0000-7000-8000-0000000000b1', 'KT7-42Q', '\\x000102030405060708090a0b0c0d0e0f', 'confirmed',
           'online', '=1+1', 'ana@example.com', 'ana@example.com', '0917 123 4567', '639171234567', 2,
           '{day} 19:00+08', '{day} 20:00+08', '{day}', 400, 357.14, 0, 42.86, 400, '{day} 09:00+08');
         insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, amount_arrived,
           arrived_on, sent_at, decision, decided_by, decided_at)
         values ('00000000-0000-7000-8000-0000000000a1', '00000000-0000-7000-8000-0000000000b1', 'gcash', '1234567890123',
           '1234567890123', 400, 400, '{day}', '{day} 09:05+08', 'approved', 1, '{day} 09:10+08');
         insert into screenshot (payment_id, mime, bytes)
         values ('00000000-0000-7000-8000-0000000000a1', 'image/webp', 'picture');
         insert into sales_document (id, kind, number, booking_id, payment_id, issued_at, issued_on, buyer_name, listed,
           before_vat, discount, vat, total, vatable_sales, vat_exempt_sales, content)
         values ('00000000-0000-7000-8000-0000000000d1', 'invoice', 1, '00000000-0000-7000-8000-0000000000b1',
           '00000000-0000-7000-8000-0000000000a1', '{day} 09:10+08', '{day}', '=1+1', 400, 357.14, 0, 42.86, 400,
           357.14, 0, '{{}}');
         insert into document_file (document_id, pdf, sha256, made_at)
         values ('00000000-0000-7000-8000-0000000000d1', 'the paper', sha256('the paper'), '{day} 09:11+08')"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&kit.admin)
        .await
        .expect("sale");
    let yours = Letter {
        kind: "yours",
        to: "ana@example.com",
        booking: "00000000-0000-7000-8000-0000000000b1".parse().ok(),
        ..Default::default()
    };
    let mut db = kit.app.db.acquire().await.expect("db");
    mail::queue(&mut db, manila(&format!("{day} 09:11")), yours)
        .await
        .expect("queued");
    sqlx::raw_sql("update email set state = 'sent', next_try_at = null")
        .execute(&kit.admin)
        .await
        .expect("sent");
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_reconciles_a_copy_agrees_and_a_damaged_one_is_found(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2027-03-03").await;
    outside.make_at("2027-03-03 19:30").await;

    let about = outside.about("hourly/2027-03-03T1930");
    assert_eq!(about["tables"]["booking"]["rows"], 1);
    assert_eq!(about["tables"]["staff"]["rows"], 3);
    for left_out in ["screenshot", "document_file"] {
        assert_eq!(about["tables"][left_out], Value::Null, "{left_out}");
    }
    let nightly = outside.about("nightly/2027-03-03");
    assert_eq!(nightly["tables"]["document_file"]["rows"], 1);
    assert_eq!(nightly["tables"]["screenshot"], Value::Null);

    let dump = outside.file("hourly/2027-03-03T1930", "tables.dump.age");
    assert!(outside.open(&dump).starts_with(b"PGDMP"));
    let app = &outside.kit.app;
    for what in super::check::ALL {
        let compared = compare(app, what).await.expect("compared");
        assert!(compared.is_right(), "{what:?}: {compared:?}");
    }

    let mut bytes = std::fs::read(&dump).expect("file");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&dump, bytes).expect("damaged");
    let compared = compare(app, What::HourlyCopy).await.expect("compared");
    let name = dump.file_name().expect("name").to_string_lossy();
    assert_eq!(compared.wrong(), [name.as_ref()]);
    std::fs::remove_file(&dump).expect("gone");
    let compared = compare(app, What::HourlyCopy).await.expect("compared");
    assert_eq!(compared.wrong(), [name.as_ref()]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_reconciles_a_damaged_invoice_file_and_a_missing_email_are_found(db: PgPool) {
    let kit = Kit::venue(db).await;
    sale(&kit, "2027-03-03").await;
    kit.at("2027-03-03 19:30");
    for what in [What::DocumentFiles, What::Emails] {
        assert!(compare(&kit.app, what).await.expect("compared").is_right());
    }
    sqlx::raw_sql("update document_file set pdf = 'another paper'; delete from email")
        .execute(&kit.admin)
        .await
        .expect("damage");
    let paper = compare(&kit.app, What::DocumentFiles)
        .await
        .expect("compared");
    assert_eq!(paper.wrong(), ["00000000-0000-7000-8000-0000000000d1"]);
    let email = compare(&kit.app, What::Emails).await.expect("compared");
    assert_eq!(email.wrong(), ["00000000-0000-7000-8000-0000000000b1"]);
}

/// Runs the job as the worker does, a round of one second and then a pause of 60, from the first to the second moment of
/// each pair. Gives the greatest age in seconds that the newest copy of this kind reached.
async fn greatest_age(outside: &Outside, kind: &str, times: &[(&str, &str)]) -> i64 {
    let app = &outside.kit.app;
    let mut greatest = 0;
    for (from, to) in times {
        let (mut now, end) = (manila(from), manila(to));
        while now <= end {
            app.clock.freeze(now);
            // Right before a round the copy is as old as it gets.
            let age = "select extract(epoch from $1 - max(made_at))::bigint from copy_made where kind = $2";
            let age: Option<i64> = sqlx::query_scalar(age)
                .bind(jiff_sqlx::ToSqlx::to_sqlx(now))
                .bind(kind)
                .fetch_one(&outside.kit.admin)
                .await
                .expect("age");
            greatest = greatest.max(age.unwrap_or(0));
            make(app).await.expect("copies");
            now += SignedDuration::from_secs(61);
        }
    }
    greatest
}

/// If all of Railway is down, at most an hour of work is missing (NFR-8).
#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_reconciles_the_hourly_copy_is_never_older_than_an_hour(db: PgPool) {
    let outside = Outside::new(db).await;
    let evening = [("2027-03-03 18:00", "2027-03-03 22:00")];
    let age = greatest_age(&outside, HOURLY, &evening).await;
    assert!((3000..=3600).contains(&age), "{age} seconds");
}

/// These are made in the first round after 4 AM. So the newest is a day old, or a month of 31 days, and one round more.
#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_reconciles_the_night_and_the_month_are_at_most_a_round_late(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2026-12-31").await;
    let nights = [
        ("2027-01-01 03:58:59", "2027-01-01 04:00:00"),
        ("2027-01-02 03:59:59", "2027-01-02 04:01:00"),
    ];
    let night = greatest_age(&outside, NIGHTLY, &nights).await;
    assert_eq!(night, 86_400 + 60);
    let next_month = [("2027-02-01 03:59:59", "2027-02-01 04:01:00")];
    let month = greatest_age(&outside, TAX_ARCHIVE, &next_month).await;
    assert_eq!(month, 2_678_400 + 60);
    assert_eq!(outside.periods("tax_archive"), ["2026-12", "2027-01"]);
}

/// When the nightly check calls somebody: at the first moment it is still right, one second later it is late. The
/// watcher outside has the same 90 minutes for the hourly copy.
#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_reconciles_the_limits_of_the_alarm(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    sale(kit, "2027-02-28").await;
    outside.make_at("2027-03-01 04:00").await;
    let waiting = Letter {
        kind: "trouble",
        to: "carla@example.com",
        ..Default::default()
    };
    let mut db = kit.app.db.acquire().await.expect("db");
    mail::queue(&mut db, manila("2027-03-01 19:00"), waiting)
        .await
        .expect("queued");
    // The invoice is from 9:10 AM.
    let gone =
        "begin; set local session_replication_role = replica; delete from document_file; commit";
    let limits = [
        (What::HourlyCopy, "2027-03-01 05:30:00", "05:30:01"),
        (What::NightlyCopy, "2027-03-02 06:00:00", "06:00:01"),
        (What::Emails, "2027-03-01 19:01:00", "19:01:01"),
        (What::DocumentFiles, "2027-02-28 09:11:00", "09:11:01"),
    ];
    for (what, right, late) in limits {
        if what == What::DocumentFiles {
            sqlx::raw_sql(gone).execute(&kit.admin).await.expect("gone");
        }
        for (time, is_right) in [(right, true), (&*format!("{} {late}", &right[..10]), false)] {
            kit.at(time);
            let compared = compare(&kit.app, what).await.expect("compared");
            assert_eq!(
                compared.is_right(),
                is_right,
                "{what:?} at {time}: {compared:?}"
            );
        }
    }
    // A month waits for its last PDF, so its archive has until the end of the second day.
    for (time, late) in [
        ("2027-04-02 23:59:59", false),
        ("2027-04-03 00:00:00", true),
    ] {
        kit.at(time);
        let compared = compare(&kit.app, What::TaxArchive).await.expect("compared");
        assert_eq!(compared.late, late, "{time}");
    }
}

/// People ask for all kinds of things, and no copy is made. The job makes them, and nothing else can.
#[sqlx::test(migrations = "../../migrations")]
async fn data_derived_single_writer_for_copies(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    kit.at("2027-03-03 18:00");
    walk_in(kit, 1).await;
    crate::sales::make_files(&kit.app).await.expect("files");
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(kit, &carla).await;
    assert_eq!(everything(kit, &carla, &pass).await.0, StatusCode::OK);
    let there = || {
        std::fs::read_dir(outside.folder.path())
            .expect("folder")
            .count()
    };
    let noted = "select count(*) from copy_made";
    assert_eq!((there(), kit.count(noted).await), (0, 0));
    make(&kit.app).await.expect("copies");
    assert_eq!(
        (there(), kit.count(noted).await),
        (2, 2),
        "hourly and nightly"
    );

    assert_eq!(written_in("into copy_made"), ["copies/store.rs"]);
    assert_eq!(written_in(".keep("), ["copies/archive.rs", "copies/mod.rs"]);
    assert_eq!(written_in("copies::make"), ["worker.rs"]);
}

/// One night all is well, before the next one byte of a copy changes, and before the last one Ana's email with the QR code
/// is gone. The clock stands still, so that no copy is late.
#[sqlx::test(migrations = "../../migrations")]
async fn watch_5_the_nightly_check_reports_a_damaged_copy_and_a_missing_email(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2027-03-03").await;
    outside.make_at("2027-03-03 19:30").await;
    heard(&outside.told);
    let night = async |day: i8| {
        let day = jiff::civil::date(2027, 3, day);
        let checked = check::nightly(&outside.kit.app, day).await;
        checked.expect("checked");
        heard(&outside.told)
    };
    assert_eq!(night(4).await, ["/nightly-check"]);

    let copy = outside.file("nightly/2027-03-03", "tables.dump.age");
    let good = std::fs::read(&copy).expect("file");
    let mut bad = good.clone();
    bad[good.len() / 2] ^= 1;
    std::fs::write(&copy, bad).expect("damaged");
    assert_eq!(night(5).await, ["/nightly-check/fail"]);

    std::fs::write(&copy, good).expect("repaired");
    assert_eq!(night(6).await, ["/nightly-check"]);
    sqlx::raw_sql("delete from email")
        .execute(&outside.kit.admin)
        .await
        .expect("no email");
    assert_eq!(night(7).await, ["/nightly-check/fail"]);
}

/// SECRET_KEY was replaced while the database of a venue was away, or it came back from an older copy. Nobody notices
/// before an owner wants to sign in, and by then the key before may be gone.
#[sqlx::test(migrations = "../../migrations")]
async fn watch_5_the_nightly_check_reports_secrets_that_do_not_open(db: PgPool) {
    let outside = Outside::new(db).await;
    outside.make_at("2027-03-03 19:30").await;
    heard(&outside.told);
    sqlx::raw_sql("update staff set totp_secret = '\\x00' where name = 'Carla'")
        .execute(&outside.kit.admin)
        .await
        .expect("sealed with another key");
    let checked = check::nightly(&outside.kit.app, jiff::civil::date(2027, 3, 4)).await;
    checked.expect("checked");
    assert_eq!(heard(&outside.told), ["/nightly-check/fail"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_9_one_copy_an_hour_and_old_ones_go(db: PgPool) {
    let outside = Outside::new(db).await;
    outside.make_at("2027-03-03 02:10").await;
    outside.make_at("2027-03-03 03:04").await;
    outside.make_at("2027-03-03 03:05").await;
    assert_eq!(
        outside.periods("hourly"),
        ["2027-03-03T0210", "2027-03-03T0305"]
    );
    assert!(
        !outside.folder.path().join("nightly").exists(),
        "not before 4 AM"
    );

    outside.make_at("2027-03-03 04:00").await;
    outside.make_at("2027-03-05 03:05").await;
    assert_eq!(
        outside.periods("hourly"),
        ["2027-03-03T0305", "2027-03-03T0400", "2027-03-05T0305"],
        "48 hours"
    );
    outside.make_at("2027-03-16 04:00").await;
    assert_eq!(outside.periods("nightly"), ["2027-03-03", "2027-03-16"]);
    outside.make_at("2027-03-17 04:00").await;
    assert_eq!(
        outside.periods("nightly"),
        ["2027-03-16", "2027-03-17"],
        "14 nights"
    );
}

/// Ana asks to be forgotten on the evening of her game. The copies from before still name her, the last one for 14 nights.
/// The same for the computer in the Philippines is in ops/test/manila.ps1.
#[sqlx::test(migrations = "../../migrations")]
async fn data_erasure_complete_in_every_copy_30_days_later(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2027-03-03").await;
    outside.make_at("2027-03-03 19:30").await;
    let carla = outside.kit.sign_in_with_codes("Carla").await;
    let ana = json!({"email": "ana@example.com"});
    let path = "/api/staff/privacy/delete";
    let (status, deleted) = outside.kit.post(path, &carla, ana).await;
    assert_eq!(status, StatusCode::OK, "{deleted}");

    // The last one is her screenshot, in the way PostgreSQL writes bytes.
    let marks = [
        "ana@example.com",
        "0917 123 4567",
        "639171234567",
        "70696374757265",
    ];
    for (night, still_there) in [
        ("2027-03-04", [true, true, true, false]),
        ("2027-03-16", [true, true, true, false]),
        ("2027-03-17", [false; 4]),
        ("2027-04-02", [false; 4]),
    ] {
        outside.make_at(&format!("{night} 04:00")).await;
        let said = outside.readable();
        assert_eq!(
            marks.map(|mark| said.contains(mark)),
            still_there,
            "{night}"
        );
        assert!(said.contains("=1+1"), "the sale itself stays");
    }
    assert_eq!(outside.periods("tax_archive"), ["2027-03"]);
}

/// Entries with nothing special in them.
async fn entries(kit: &Kit, how_many: usize) {
    let mut db = kit.app.db.begin().await.expect("begin");
    for _ in 0..how_many {
        let entry = Entry {
            by: By::System,
            action: "clean_up.done",
            booking: None,
            old: None,
            new: None,
            reason: None,
        };
        let written = activity::write(&mut db, kit.app.clock.now(), entry).await;
        written.expect("entry");
    }
    db.commit().await.expect("commit");
}

/// What the check of the last night says about the log, and what the entries alone say.
async fn log_check(kit: &Kit) -> (i64, i64) {
    let night = "select (result->'activity_log'->>'wrong')::bigint from job_run where name = 'nightly_check'
        order by period desc limit 1";
    let neighbours = "select count(*) from activity_log_broken";
    (kit.count(night).await, kit.count(neighbours).await)
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_55_a_log_that_was_cut_short_is_found(db: PgPool) {
    let outside = Outside::new(db).await;
    entries(&outside.kit, 8).await;
    outside.make_at("2027-03-03 04:00").await;
    assert_eq!(log_check(&outside.kit).await, (0, 0));
    let cut = "begin; set local booking.purge = 'on';
        delete from activity_log where id > (select max(id) - 5 from activity_log); commit";
    sqlx::raw_sql(cut)
        .execute(&outside.kit.admin)
        .await
        .expect("cut");
    // Others follow, with the numbers that are free again.
    entries(&outside.kit, 9).await;
    outside.make_at("2027-03-04 04:00").await;
    let (night, neighbours) = log_check(&outside.kit).await;
    assert_eq!(neighbours, 0, "every entry fits the one before it");
    assert_eq!(
        night, 2,
        "neither the hourly nor the nightly copy fits any more"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_55_a_log_that_was_calculated_anew_is_found(db: PgPool) {
    let outside = Outside::new(db).await;
    entries(&outside.kit, 8).await;
    outside.make_at("2027-03-03 04:00").await;
    let anew = "begin; set local booking.purge = 'on';
        update activity_log set who = 'Mia' where id = 3;
        do $$ declare e activity_log; before bytea := ''; begin
          for e in select * from activity_log order by id loop
            before := log_entry_chain(before, e);
            update activity_log set chain = before where id = e.id;
          end loop;
        end $$; commit";
    sqlx::raw_sql(anew)
        .execute(&outside.kit.admin)
        .await
        .expect("anew");
    outside.make_at("2027-03-04 04:00").await;
    assert_eq!(log_check(&outside.kit).await, (2, 0));
}

/// Going back to an older copy looks like a log that was cut short. The command that the owner runs then explains it.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_55_after_a_restore_the_check_knows_why_the_log_is_shorter(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    entries(kit, 8).await;
    outside.make_at("2027-03-03 04:00").await;
    entries(kit, 1).await;
    outside.make_at("2027-03-03 05:00").await;
    let back = "begin; set local booking.purge = 'on';
        delete from activity_log where id = (select max(id) from activity_log);
        delete from copy_made where period = '2027-03-03T0500'; commit";
    let run = async || {
        sqlx::raw_sql(back).execute(&kit.admin).await.expect("back");
        entries(kit, 3).await;
    };
    run().await;
    let says = after_restore(&kit.app, &seen(0, 0)).await.expect("noted");
    let copies = "gone here: 1. The oldest is hourly/2027-03-03T0500.";
    assert!(says.ends_with(copies), "{says}");
    outside.make_at("2027-03-04 04:00").await;
    assert_eq!(log_check(kit).await, (0, 0));

    // Later somebody cuts the log for real.
    run().await;
    outside.make_at("2027-03-05 04:00").await;
    assert_eq!(log_check(kit).await, (2, 0));
}

/// Leo buys an hour at the counter. Gives the paper of the sale.
async fn walk_in(kit: &Kit, court: i32) -> Value {
    let ben = kit.sign_in("Ben").await;
    let form = json!({
        "court_id": court, "hours": [manila("2027-03-03 19:00")], "name": "Leo", "method": "cash",
    });
    let (status, answer) = kit.post("/api/staff/walk-ins", &ben, form).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["booking"]["documents"][0].clone()
}

fn seen(last_invoice: i32, last_credit_memo: i32) -> Seen {
    Seen {
        last_invoice,
        last_credit_memo,
        back_to_paper: false,
    }
}

/// The restored database ends with invoice 118. Resend knows 120, and Leo has seen 121 on the counter's screen.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_35_after_a_restore_no_number_is_given_twice(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    kit.at("2027-03-03 18:00");
    kit.permit(118).await;
    let says = after_restore(&kit.app, &seen(121, 2)).await.expect("noted");
    assert!(
        says.starts_with("Used up to: invoice 121, credit memo 2."),
        "{says}"
    );
    assert_eq!(walk_in(kit, 1).await["number"], 122);
    // Lower than the last one here: nothing changes, and nothing is written down.
    after_restore(&kit.app, &seen(119, 0)).await.expect("noted");
    assert_eq!(walk_in(kit, 2).await["number"], 123);
    let noted = "select count(*) from activity_log where action = 'invoices.after_restore'";
    assert_eq!(kit.count(noted).await, 1);

    // A slip of the finger, and a number that the BIR has not given.
    sqlx::raw_sql("update number_series set range_to = 5000")
        .execute(&kit.admin)
        .await
        .expect("range");
    for (typed, says) in [
        (1240, "more than 1000 numbers"),
        (5001, "ends with invoice 5000"),
    ] {
        let refused = after_restore(&kit.app, &seen(typed, 0)).await;
        let message = refused.expect_err("refused").message;
        assert!(message.contains(says), "{message}");
    }
    assert_eq!(walk_in(kit, 3).await["number"], 124);
}

/// Another hosting company needs a new permit (R-39), so sales go back to paper until the owner starts again.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_38_back_to_paper_invoices_after_a_move_to_another_host(db: PgPool) {
    let outside = Outside::new(db).await;
    let kit = &outside.kit;
    kit.at("2027-03-03 18:00");
    kit.permit(118).await;
    assert_eq!(walk_in(kit, 1).await["kind"], "invoice");
    let paper = Seen {
        back_to_paper: true,
        ..seen(119, 0)
    };
    let says = after_restore(&kit.app, &paper).await.expect("noted");
    assert!(says.ends_with("an invoice on paper."), "{says}");
    let receipt = walk_in(kit, 2).await;
    assert_eq!(
        (&receipt["kind"], &receipt["number"]),
        (&json!("payment_receipt"), &Value::Null)
    );
    let waits = "select count(*) from booking where paper_needed and paper_number is null";
    assert_eq!(kit.count(waits).await, 1);

    let carla = kit.sign_in_with_codes("Carla").await;
    let answered = json!({
        "certificate_number": "AC_000_032027_000009", "certificate_date": "2027-03-03",
        "permit_number": "PERMIT-2027-0009", "permit_date": "2027-03-03",
        "range_from": 1, "range_to": 999_999, "confirm": true,
    });
    let (status, bir) = kit
        .send(
            Method::PUT,
            "/api/staff/bir",
            &carla,
            Uuid::now_v7(),
            answered,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{bir}");
    let invoice = walk_in(kit, 3).await;
    assert_eq!(
        (&invoice["kind"], &invoice["number"]),
        (&json!("invoice"), &json!(120))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_10_the_archive_of_a_month_is_written_once(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2027-02-28").await;
    outside.make_at("2027-03-01 03:59").await;
    assert!(!outside.folder.path().join("tax_archive").exists());
    outside.make_at("2027-03-01 04:00").await;
    let about = outside.about("tax_archive/2027-02");
    for table in ["sales_document", "payment", "document_file"] {
        assert_eq!(about["tables"][table]["rows"], 1, "{table}");
    }
    let path = outside.file("tax_archive/2027-02", "archive.zip.age");
    let mut zip = zip::ZipArchive::new(Cursor::new(outside.open(&path))).expect("zip");
    let mut paper = String::new();
    zip.by_name("files/invoice-000001.pdf")
        .expect("invoice")
        .read_to_string(&mut paper)
        .expect("read");
    assert_eq!(paper, "the paper");
    // Its files are in the archive now, so the nightly copy leaves them out.
    outside.make_at("2027-03-02 04:00").await;
    let nightly = outside.about("nightly/2027-03-02");
    assert_eq!(nightly["tables"]["document_file"]["rows"], 0);

    // The app forgets that it made it, as after a restore from an older copy. What is there stays.
    let before = std::fs::read(&path).expect("file");
    sqlx::raw_sql("delete from copy_made where kind = 'tax_archive'")
        .execute(&outside.kit.admin)
        .await
        .expect("forgotten");
    outside.make_at("2027-03-02 05:00").await;
    assert_eq!(outside.about("tax_archive/2027-02"), about);
    assert_eq!(std::fs::read(&path).expect("file"), before);
    let compared = compare(&outside.kit.app, What::TaxArchive).await;
    assert!(compared.expect("compared").is_right());
}

/// Two nights as the worker does them: the clean-up at 3 AM, the copies at 4. The years are over already, because the
/// database deletes no tax record before its day has come.
#[sqlx::test(migrations = "../../migrations")]
async fn data_retention_purge_of_a_tax_archive_after_ten_years(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2015-03-03").await;
    outside.make_at("2015-04-01 04:00").await;
    // The venue is still in business, so there is an archive to make when the year ends.
    outside.kit.at("2025-12-05 10:00");
    entries(&outside.kit, 1).await;
    for (day, there) in [
        ("2025-12-31", &["2015-03", "2015-04"][..]),
        ("2026-01-01", &["2025-12"]),
    ] {
        outside.kit.at(&format!("{day} 03:00"));
        let night = crate::people::settings::clean_up(&outside.kit.app).await;
        night.expect("clean-up");
        outside.make_at(&format!("{day} 04:00")).await;
        assert_eq!(outside.periods("tax_archive"), there, "{day}");
    }
}

/// The list of a month is opened in a spreadsheet too. The player's name is =1+1.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_text_as_code_in_the_tax_archive(db: PgPool) {
    let outside = Outside::new(db).await;
    sale(&outside.kit, "2027-02-28").await;
    outside.make_at("2027-03-01 04:00").await;
    let path = outside.file("tax_archive/2027-02", "archive.zip.age");
    let mut zip = zip::ZipArchive::new(Cursor::new(outside.open(&path))).expect("zip");
    let mut list = String::new();
    zip.by_name("sales_document.csv")
        .expect("list")
        .read_to_string(&mut list)
        .expect("read");
    assert!(!list.contains(",=1+1"), "a formula runs: {list}");
    assert!(list.contains(",'=1+1,"), "the name is there: {list}");
}

const EVERYTHING: &str = "/api/staff/downloads/everything.zip";
const ASK: &str = "/api/staff/downloads/everything";
const DISCOUNTS: &str = "/api/staff/downloads/discounts.csv?from=2027-03-01&to=2027-03-03";

/// The cookie that an owner gets for a fresh code.
async fn pass(kit: &Kit, owner: &As) -> String {
    let request = kit.request(Method::POST, ASK, owner, Uuid::now_v7());
    let answer = kit
        .answer(request.body(Body::empty()).expect("request"))
        .await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
    let cookie = answer.headers()[header::SET_COOKIE].to_str().expect("text");
    cookie.split(';').next().expect("cookie").to_owned()
}

async fn everything(kit: &Kit, who: &As, pass: &str) -> (StatusCode, Vec<u8>) {
    let request = kit.request(Method::GET, EVERYTHING, who, Uuid::now_v7());
    let request = request.header(header::COOKIE, pass).body(Body::empty());
    kit.raw(request.expect("request")).await
}

/// Carla's computer stands open, or somebody has copied her cookie.
#[sqlx::test(migrations = "../../migrations")]
async fn threat_stolen_session_does_not_open_the_data_of_everybody(db: PgPool) {
    let kit = Kit::venue(db).await;
    kit.at("2027-03-03 18:00");
    let carla = kit.sign_in_with_codes("Carla").await;
    let As::Codes(token, _) = &carla else {
        panic!("a session with codes")
    };
    let stolen = As::Staff(token.clone());
    for (method, address) in [
        (Method::GET, EVERYTHING),
        (Method::POST, ASK),
        (Method::GET, DISCOUNTS),
    ] {
        let answer = kit.send(method, address, &stolen, Uuid::now_v7(), Value::Null);
        let (status, body) = answer.await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::FORBIDDEN, &json!("code_needed"))
        );
    }

    let real = pass(&kit, &carla).await;
    let (name, value) = real.split_once('=').expect("cookie");
    let (ends, sign) = value.split_once('.').expect("two parts");
    let later = ends.parse::<i64>().expect("seconds") + 3600;
    let refused = StatusCode::FORBIDDEN;
    for made_up in [format!("{name}={later}.{sign}"), format!("{name}={ends}.")] {
        assert_eq!(everything(&kit, &stolen, &made_up).await.0, refused);
    }
    assert_eq!(everything(&kit, &stolen, &real).await.0, StatusCode::OK);
    kit.at("2027-03-03 18:01");
    assert_eq!(everything(&kit, &stolen, &real).await.0, refused);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_the_owner_downloads_everything(db: PgPool) {
    let kit = Kit::venue(db).await;
    sale(&kit, "2027-03-01").await;
    sqlx::raw_sql(
        "insert into other_venue values ('venue_neighbour', 'https://neighbour.example');
         insert into venue_place values ('venue_7', true);
         insert into copy_made values ('hourly', 'x', 'x', 1, 'x', '{\"of a neighbour\": 1}', '2027-03-01 09:00+08');
         update staff set password_hash = 'made-up-hash';
         update booking set old_links = array[decode('0f0e0d0c0b0a09080706050403020100', 'hex')];
         insert into email (id, kind, state, created_at, data) values (gen_random_uuid(), 'set_password', 'sent',
           '2027-03-01 09:00+08', '{\"purpose\": \"invite\", \"link\": \"https://made.up/password\"}')",
    )
    .execute(&kit.admin)
    .await
    .expect("another venue");
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(&kit, &carla).await;
    let ben = kit.sign_in("Ben").await;
    assert_eq!(everything(&kit, &ben, &pass).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        everything(&kit, &As::Player, &pass).await.0,
        StatusCode::UNAUTHORIZED
    );

    let (status, bytes) = everything(&kit, &carla, &pass).await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut read = |name: &str| {
        let mut bytes = Vec::new();
        let mut file = zip.by_name(name).expect(name);
        file.read_to_end(&mut bytes).expect("read");
        bytes
    };
    let dump = String::from_utf8(read("database.sql")).expect("text");
    assert!(dump.contains("=1+1"), "the bookings are in it");
    // Ana's private link and the one before it, a password, and the link with which somebody sets one.
    let opens = [
        "000102030405060708090a0b0c0d0e0f",
        "0f0e0d0c0b0a09080706050403020100",
        "made-up-hash",
        "made.up/password",
    ];
    for opens in opens {
        assert!(!dump.contains(opens), "{opens}");
    }
    assert!(
        !dump.contains("neighbour"),
        "the owner sees who else is here"
    );
    assert_eq!(read("files/invoice-000001.pdf"), b"the paper");
    // [FR-50] The same files as the single downloads. The player's name is =1+1 and stays text.
    for list in ["sales", "discounts", "bookings", "payments"] {
        let csv = read(&format!("spreadsheets/{list}.csv"));
        let address = format!("/api/staff/downloads/{list}.csv?from=2027-03-01&to=2027-03-01");
        let request = kit.request(Method::GET, &address, &carla, Uuid::now_v7());
        let request = request.body(axum::body::Body::empty()).expect("request");
        assert_eq!(csv, kit.raw(request).await.1, "{list}");
        let csv = String::from_utf8(csv).expect("text");
        assert!(!csv.contains(",=1+1"), "a formula runs: {csv}");
        assert_eq!(csv.contains(",'=1+1"), list != "discounts", "{list}: {csv}");
    }
    assert!(!read("spreadsheets/log.csv").is_empty());
    let log = "select count(*) from activity_log where action = 'everything.downloaded'";
    assert_eq!(kit.count(log).await, 1);
}

/// A paper of which only the content is read.
fn drawable(kit: &Kit) -> Paper {
    let nothing = Money::new(0, 2);
    Paper {
        kind: PaperKind::PaymentReceipt,
        number: None,
        date: "1 March 2027".into(),
        made_at: kit.app.clock.now(),
        seller: Seller {
            registered_name: "Sample Courts Inc.".into(),
            trade_name: "Sample Courts".into(),
            tin: "000-000-000-00000".into(),
            address: "1 Sample Street, Makati City".into(),
        },
        buyer: Buyer {
            name: "Ana".into(),
            company: None,
        },
        lines: vec![Line {
            text: "Court 2".into(),
            hours: 1,
            price: nothing,
            amount: nothing,
        }],
        before_vat: nothing,
        discount: None,
        vat: nothing,
        total: nothing,
        payments: vec![],
        approvals: None,
        paper_invoice: None,
        corrects: None,
        sample: true,
        reprint: false,
    }
}

/// In the seconds after an approval or a restore a paper has no PDF yet, and one that is broken never gets one.
#[sqlx::test(migrations = "../../migrations")]
async fn fr_62_no_paper_is_left_out_without_a_word(db: PgPool) {
    let kit = Kit::venue(db).await;
    sale(&kit, "2027-03-01").await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let before = pass(&kit, &carla).await;
    let mut admin = kit.admin.acquire().await.expect("admin");
    let free = "set session_replication_role = replica; delete from document_file";
    sqlx::raw_sql(free)
        .execute(&mut *admin)
        .await
        .expect("gone");

    // It cannot be drawn: the page says so, and a download that is already allowed breaks off.
    let answer = kit.send(Method::POST, ASK, &carla, Uuid::now_v7(), Value::Null);
    let (status, body) = answer.await;
    assert_eq!(status, StatusCode::CONFLICT);
    let message = body["message"].as_str().expect("message");
    assert!(message.starts_with("PDFs still missing: 1."), "{message}");
    let (status, _) = everything(&kit, &carla, &before).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    // It is only late: the download draws it, and once the worker has saved it, the owner may ask again.
    sqlx::query("update sales_document set content = $1")
        .bind(serde_json::to_value(drawable(&kit)).expect("content"))
        .execute(&mut *admin)
        .await
        .expect("drawable");
    let (status, bytes) = everything(&kit, &carla, &before).await;
    assert_eq!(status, StatusCode::OK);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut file = Vec::new();
    zip.by_name("files/invoice-000001.pdf")
        .expect("the invoice")
        .read_to_end(&mut file)
        .expect("read");
    assert!(file.starts_with(b"%PDF"));
    let saved = "select count(*) from document_file";
    assert_eq!(kit.count(saved).await, 0);
    crate::sales::make_files(&kit.app).await.expect("files");
    assert_eq!(kit.count(saved).await, 1);
    pass(&kit, &carla).await;
}

/// Two venues write to the same storage and tell the same watcher.
async fn outside_for_two(db: PgPool) -> (Two, TempDir, Arc<Mutex<Vec<String>>>) {
    let (mut first, mut second) = twins(db).await;
    let told = watcher_for(&mut first).await;
    let folder = tempfile::tempdir().expect("folder");
    let settings = Arc::make_mut(&mut first.app.settings);
    settings.copy_endpoint = format!("file://{}", folder.path().display());
    let public_url = second.app.settings.public_url.clone();
    second.app.settings = Arc::new(crate::config::Settings {
        public_url,
        ..(*first.app.settings).clone()
    });
    (Two::of(first, second), folder, told)
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_63_copies_lie_apart_and_one_signal_waits_for_every_venue(db: PgPool) {
    let (two, folder, told) = outside_for_two(db).await;
    let both = [&two.first, &two.second];
    let all_at = |time: &str| both.iter().for_each(|kit| kit.at(time));
    walk_in(&two.second, 1).await;
    let files = crate::sales::make_files(&two.second.app).await;
    files.expect("files");
    all_at("2027-03-04 04:00");
    make(&two.first.app).await.expect("copies");
    assert_eq!(heard(&told), [""; 0], "the second venue has no copy yet");
    make(&two.second.app).await.expect("copies");
    assert_eq!(heard(&told), ["/hourly-copy", "/nightly-check"]);

    // Each copy says whose it is, so that nobody restores one venue over another.
    for (kit, bookings) in both.into_iter().zip([0, 1]) {
        let at = folder.path().join(&*kit.app.name);
        let about = std::fs::read(at.join("nightly/2027-03-04/about.json")).expect("about.json");
        let about: Value = serde_json::from_slice(&about).expect("json");
        assert_eq!(about["venue"], json!(kit.app.settings.public_url));
        assert_eq!(about["tables"]["booking"]["rows"], bookings);
    }
    for kit in both {
        for what in [What::HourlyCopy, What::NightlyCopy] {
            assert!(compare(&kit.app, what).await.expect("compared").is_right());
        }
    }

    // An hour later the second venue makes none, so the signal stays away.
    all_at("2027-03-04 05:01");
    make(&two.first.app).await.expect("copies");
    assert_eq!(heard(&told), [""; 0]);
    // The last signal may be an hour younger than the last copy of that venue. So the watcher is told after 90 minutes.
    all_at("2027-03-04 05:30");
    late(&two.first.app).await.expect("looked");
    assert_eq!(heard(&told), [""; 0]);
    all_at("2027-03-04 05:31");
    late(&two.first.app).await.expect("looked");
    assert_eq!(heard(&told), ["/hourly-copy/fail"]);

    // Trouble at one venue is told at once, and the other one does not cover it up.
    sqlx::raw_sql(
        "alter table activity_log disable trigger user; update activity_log set who = 'x'",
    )
    .execute(&two.second.admin)
    .await
    .expect("tampered");
    let day = jiff::civil::date(2027, 3, 5);
    for kit in [&two.second, &two.first] {
        check::nightly(&kit.app, day).await.expect("checked");
    }
    assert_eq!(heard(&told), ["/nightly-check/fail"]);
}

/// Old copies are deleted by their place in the storage. Those of a neighbour must not be in reach.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_venue_deletes_only_its_own_old_copies(db: PgPool) {
    let (two, folder, _) = outside_for_two(db).await;
    for kit in [&two.first, &two.second] {
        kit.at("2027-03-04 04:00");
        make(&kit.app).await.expect("copies");
    }
    for month_later in ["2027-04-04 04:00", "2027-04-04 05:00"] {
        two.first.at(month_later);
        make(&two.first.app).await.expect("copies");
    }
    let old = "nightly/2027-03-04/about.json";
    assert!(!folder.path().join(old).exists());
    assert!(folder.path().join(&*two.second.app.name).join(old).exists());
}

/// Cloudflare locks and deletes by the beginning of a name. The runbook says which beginnings the owner types.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_the_rules_of_the_storage_reach_the_copies_of_every_venue(db: PgPool) {
    let (two, folder, _) = outside_for_two(db).await;
    let runbook = include_str!("../../../../docs/RUNBOOK.md");
    for (kit, example) in [(&two.first, ""), (&two.second, "venue_1a2b3c4d5e/")] {
        kit.at("2027-03-03 18:00");
        walk_in(kit, 1).await;
        crate::sales::make_files(&kit.app).await.expect("files");
        kit.at("2027-04-01 04:00");
        make(&kit.app).await.expect("copies");
        for kind in [HOURLY, NIGHTLY, TAX_ARCHIVE] {
            let there = folder.path().join(&*kit.app.name).join(kind);
            assert!(there.is_dir(), "{}", there.display());
            let typed = format!("`{example}{kind}/`");
            assert!(runbook.contains(&typed), "{typed} is not in the runbook");
        }
    }
}

/// Each one lies on the disk of the server until its last byte is sent, and the copies of all venues need that disk.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_one_download_of_everything_at_a_time(db: PgPool) {
    let kit = Kit::venue(db).await;
    let carla = kit.sign_in_with_codes("Carla").await;
    let pass = pass(&kit, &carla).await;
    // With its pass a download needs no code, and Carla has only ten.
    let As::Codes(token, _) = &carla else {
        panic!("a session with codes")
    };
    let signed_in = As::Staff(token.clone());
    let request = kit.request(Method::GET, EVERYTHING, &carla, Uuid::now_v7());
    let request = request.header(header::COOKIE, &pass).body(Body::empty());
    let unread = kit.answer(request.expect("request")).await;
    assert_eq!(unread.status(), StatusCode::OK);

    assert_eq!(
        everything(&kit, &signed_in, &pass).await.0,
        StatusCode::CONFLICT
    );
    let (status, says) = kit.post(ASK, &carla, Value::Null).await;
    assert_eq!(
        (status, &says["code"]),
        (StatusCode::CONFLICT, &json!("download_running"))
    );
    drop(unread);
    assert_eq!(everything(&kit, &signed_in, &pass).await.0, StatusCode::OK);

    // Whoever breaks off gets no second one while pg_dump still works for the first. Here it waits for a table.
    let mut table = kit.admin.begin().await.expect("begin");
    sqlx::query("lock table other_venue in access exclusive mode")
        .execute(&mut *table)
        .await
        .expect("locked");
    let second = std::time::Duration::from_secs(1);
    let broken_off = tokio::time::timeout(second * 2, everything(&kit, &signed_in, &pass)).await;
    assert!(broken_off.is_err(), "pg_dump did not wait for the table");
    assert_eq!(
        everything(&kit, &signed_in, &pass).await.0,
        StatusCode::CONFLICT
    );
    table.rollback().await.expect("open again");
    let free = async {
        while everything(&kit, &signed_in, &pass).await.0 != StatusCode::OK {
            tokio::time::sleep(second / 10).await;
        }
    };
    let free = tokio::time::timeout(second * 20, free).await;
    assert!(free.is_ok(), "the lock stays after the work has ended");
}

/// Carla has the same number at both venues, and both share one SECRET_KEY.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_a_pass_for_everything_counts_at_one_venue(db: PgPool) {
    let (first, second) = twins(db).await;
    let here = first.sign_in_with_codes("Carla").await;
    let there = second.sign_in("Carla").await;
    let pass = pass(&first, &here).await;
    assert_eq!(
        everything(&second, &there, &pass).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(everything(&first, &here, &pass).await.0, StatusCode::OK);
}
