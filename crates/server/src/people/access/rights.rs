//! The walk through all rights (NFR-16, FR-52): every address, called by every kind of visitor.

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use rules::{Channel, input};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::bookings::{self, New};
use crate::routes::{self, PastTheGuard, Who};
use crate::testkit::{As, Kit, manila};
use crate::venues::tests::{Two, twins};

/// Written by hand from the table "People and what each may do" in requirements.md, never copied from the code: a
/// wrong `Who` in the code has to differ from this list. `{}` stands for one part of the address.
/// Lines whose address is not built yet do no harm.
const RIGHTS: &[(Who, &[&str])] = &[
    // Free hours and prices, holding hours, and what comes before signing in.
    (
        Who::Everyone,
        &[
            "GET /api/venue",
            "GET /api/days/{}",
            "GET /api/pictures/{}",
            "POST /api/quote",
            "POST /api/bookings",
            "POST /api/staff/sign-in",
            "POST /api/staff/sign-out",
            "POST /api/staff/password/forgot",
            "GET /healthz",
            "GET /readyz",
            // Only in the program for tests.
            "POST /test/clock",
        ],
    ),
    // One's own booking.
    (
        Who::BookingLink,
        &[
            "GET /api/booking",
            "GET /api/booking/qr.png",
            "GET /api/booking/documents/{}",
            "POST /api/booking/proof",
        ],
    ),
    // A link from an email, a signature or a key, which the handler checks.
    (
        Who::Checked,
        &[
            "GET /api/staff/link",
            "POST /api/staff/first",
            "GET /api/staff/link/qr.png",
            "POST /api/staff/link",
            "POST /hooks/resend",
            "GET /metrics",
        ],
    ),
    // One's own account.
    (
        Who::StaffPasswordDue,
        &["GET /api/staff/me", "POST /api/staff/password"],
    ),
    // Screenshots and invoices. To a stranger they do not exist.
    (
        Who::StaffFile,
        &[
            "GET /api/staff/payments/{}/picture",
            "GET /api/staff/documents/{}",
        ],
    ),
    // Every booking, decisions, walk-ins, blocks, check-in, moves, refunds, contact details, closing totals, missing
    // invoice numbers.
    (
        Who::Staff,
        &[
            "GET /api/staff/desk",
            "GET /api/staff/payments/{}",
            "POST /api/staff/payments/{}/reference",
            "POST /api/staff/payments/{}/approve",
            "POST /api/staff/payments/{}/reject",
            "POST /api/staff/payments/{}/take-back",
            "POST /api/staff/quote",
            "POST /api/staff/walk-ins",
            "POST /api/staff/blocks/look",
            "GET /api/staff/blocks",
            "POST /api/staff/blocks",
            "GET /api/staff/blocks/{}",
            "PUT /api/staff/blocks/{}",
            "DELETE /api/staff/blocks/{}",
            "POST /api/staff/check-in",
            "POST /api/staff/bookings/find",
            "GET /api/staff/bookings/{}",
            "POST /api/staff/bookings/{}/no-card",
            "POST /api/staff/bookings/{}/undo-check-in",
            "POST /api/staff/bookings/{}/missed",
            "POST /api/staff/bookings/{}/undo-missed",
            "POST /api/staff/bookings/{}/contact",
            "POST /api/staff/bookings/{}/send-again",
            "POST /api/staff/bookings/{}/move",
            "POST /api/staff/bookings/{}/refund",
            "POST /api/staff/bookings/{}/paper-number",
            "GET /api/staff/to-settle",
            "POST /api/staff/to-settle/{}/close",
            "GET /api/staff/money/{}",
            "GET /api/staff/paper-missing",
        ],
    ),
    // Reversing, correcting invoices, the venue, the whole log, downloads, finding a person.
    (
        Who::Owner,
        &[
            "POST /api/staff/bookings/{}/reverse",
            "POST /api/staff/bookings/{}/correct-invoice",
            "GET /api/staff/success",
            "GET /api/staff/downloads/sales.csv",
            "GET /api/staff/downloads/bookings.csv",
            "GET /api/staff/downloads/payments.csv",
            "GET /api/staff/downloads/log.csv",
            "GET /api/staff/downloads/everything.zip",
            "GET /api/staff/settings",
            "POST /api/staff/settings/pictures",
            "POST /api/staff/settings/courts",
            "PUT /api/staff/settings/courts/{}",
            "PUT /api/staff/settings/opening-hours",
            "PUT /api/staff/settings/prices",
            "PUT /api/staff/settings/marked-dates",
            "POST /api/staff/setup/finish",
            "GET /api/staff/bir",
            "GET /api/staff/bir/samples/{}",
            "GET /api/staff/log",
            "POST /api/staff/privacy/find",
            "GET /api/staff/venues",
        ],
    ),
    // Payment accounts, staff, tax details, deleting a person, the data of everybody in one file, the list of discounts
    // with its ID numbers, and venues for others.
    (
        Who::OwnerWithCode,
        &[
            "PUT /api/staff/settings/venue",
            "POST /api/staff/settings/accounts",
            "PUT /api/staff/settings/accounts/{}",
            "POST /api/staff/settings/staff",
            "PUT /api/staff/settings/staff/{}",
            "POST /api/staff/settings/staff/{}/invite",
            "PUT /api/staff/bir",
            "POST /api/staff/privacy/delete",
            "POST /api/staff/downloads/everything",
            "GET /api/staff/downloads/discounts.csv",
            "POST /api/staff/venues",
        ],
    ),
];

/// The right that the table gives to an address.
fn right(method: &Method, path: &str) -> Option<Who> {
    let same = |line: &str| {
        let (its_method, its_path) = line.split_once(' ').unwrap_or_default();
        its_method == method.as_str()
            && its_path.split('/').count() == path.split('/').count()
            && its_path
                .split('/')
                .zip(path.split('/'))
                .all(|(its, part)| its == "{}" || its == part)
    };
    let row = RIGHTS
        .iter()
        .find(|(_, lines)| lines.iter().any(|l| same(l)));
    row.map(|(who, _)| *who)
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_16_every_address_has_the_right_that_the_table_gives_it(db: PgPool) {
    let kit = Kit::empty(db).await;
    let mut wrong = Vec::new();
    for (method, path, who) in routes::all(&kit.app).list {
        match right(&method, path) {
            Some(right) if right == who => {}
            Some(right) => wrong.push(format!("{method} {path} lets in {who:?}, not {right:?}")),
            None => wrong.push(format!("{method} {path} ({who:?}) is missing in the list")),
        }
    }
    assert!(
        wrong.is_empty(),
        "\nA new address? Look up in \"People and what each may do\" (requirements.md) who may use it, and add it to \
         RIGHTS in crates/server/src/people/access/rights.rs. Do not change RIGHTS to fit the code.\n{}\n",
        wrong.join("\n")
    );
}

/// Those who call, from the least to the most.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Visitor {
    Nobody,
    WrongLink,
    OtherLink,
    Clerk,
    OwnerWithoutCode,
    OwnerWithCode,
}

use Visitor::*;

/// None: the guard lets them in. Otherwise the refusal.
fn refusal(who: Who, visitor: Visitor) -> Option<StatusCode> {
    let staff = matches!(visitor, Clerk | OwnerWithoutCode | OwnerWithCode);
    let allowed = match who {
        Who::Everyone | Who::Checked => true,
        // Someone with the link of another booking gets in, and there finds only that other booking.
        Who::BookingLink => visitor == OtherLink,
        Who::Staff | Who::StaffFile | Who::StaffPasswordDue => staff,
        Who::Owner => matches!(visitor, OwnerWithoutCode | OwnerWithCode),
        Who::OwnerWithCode => visitor == OwnerWithCode,
    };
    let status = match who {
        Who::BookingLink | Who::StaffFile => StatusCode::NOT_FOUND,
        _ if staff => StatusCode::FORBIDDEN,
        _ => StatusCode::UNAUTHORIZED,
    };
    (!allowed).then_some(status)
}

struct Booked {
    id: Uuid,
    code: String,
    link: String,
}

async fn booked(kit: &Kit, name: &str, court: i32) -> Booked {
    let now = kit.app.clock.now();
    let new = New {
        state: "to_check",
        channel: Channel::Online,
        court: Some(court),
        hours: vec![manila("2027-03-03 19:00")],
        name: name.to_owned(),
        email: input::email("someone@example.com").ok(),
        mobile: input::mobile("0917 123 4567").ok(),
        company: None,
        discount: None,
        card_seen: false,
        made_by: None,
    };
    let mut tx = kit.app.db.begin().await.expect("begin");
    let made = bookings::make(&mut tx, now, &new).await.expect("made");
    let made = made.expect("a free hour");
    tx.commit().await.expect("commit");
    Booked {
        id: made.id,
        link: auth::link_text(&made.code, &made.secret),
        code: made.code,
    }
}

/// Each table with a finger print of what is in it.
async fn everything(kit: &Kit) -> Vec<(String, String)> {
    let one_each: String = sqlx::query_scalar(
        "select string_agg(format('select %L, coalesce(md5(string_agg(t::text, ''|'' order by t::text)), '''') from %I t',
           tablename, tablename), ' union all ') || ' order by 1' from pg_tables where schemaname = 'public'",
    )
    .fetch_one(&kit.admin)
    .await
    .expect("tables");
    sqlx::query_as(sqlx::AssertSqlSafe(one_each))
        .fetch_all(&kit.admin)
        .await
        .expect("finger prints")
}

/// The address with something real in place of each `{part}`.
fn filled(path: &str, booking: &Booked) -> String {
    let part = |part: &str| match part {
        "{code}" => booking.code.clone(),
        "{day}" => "2027-03-03".to_owned(),
        _ if part.starts_with('{') => booking.id.to_string(),
        _ => part.to_owned(),
    };
    path.split('/').map(part).collect::<Vec<_>>().join("/")
}

/// Calls every address with every visitor. Those whom the table refuses do not get past the guard and change nothing.
async fn walk(kit: &Kit, visitors: &[Visitor], only: impl Fn(Who) -> bool) -> usize {
    let hers = booked(kit, "Ana Cruz", 2).await;
    let other = booked(kit, "Leo Reyes", 3).await;
    let wrong_link = format!("{}.{}", hers.code, auth::as_text(&[7; 32]));
    let mut refused = 0;
    for (method, path, _) in routes::all(&kit.app).list {
        let Some(who) = right(&method, path).filter(|who| only(*who)) else {
            continue;
        };
        for visitor in visitors {
            let caller = match visitor {
                Nobody => As::Player,
                WrongLink => As::Link(wrong_link.clone()),
                OtherLink => As::Link(other.link.clone()),
                Clerk => kit.sign_in("Ben").await,
                OwnerWithoutCode => kit.sign_in("Carla").await,
                OwnerWithCode => kit.sign_in_with_codes("Carla").await,
            };
            let what = format!("{method} {path} by {visitor:?}");
            let before = everything(kit).await;
            let request = kit
                .request(
                    method.clone(),
                    &filled(path, &hers),
                    &caller,
                    Uuid::now_v7(),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"));
            let answer = kit.answer(request.expect("request")).await;
            let got_in = answer.extensions().get::<PastTheGuard>().is_some();
            let status = answer.status();
            let kept = answer.headers().get(header::CACHE_CONTROL).cloned();
            let body = axum::body::to_bytes(answer.into_body(), usize::MAX).await;
            let body = String::from_utf8_lossy(&body.expect("body")).into_owned();
            if let Some(expected) = refusal(who, *visitor) {
                refused += 1;
                assert!(!got_in, "{what} got past the guard");
                assert_eq!(status, expected, "{what}: {body}");
                assert_eq!(before, everything(kit).await, "{what} changed something");
                assert_eq!(kept.expect("a header"), "no-store", "{what}");
            } else {
                assert!(got_in, "{what} was refused: {status} {body}");
            }
            if matches!(visitor, Nobody | WrongLink | OtherLink) {
                assert!(!body.contains("Ana Cruz"), "{what} sees her booking");
            }
        }
    }
    refused
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_16_only_those_allowed_get_past_the_guard(db: PgPool) {
    let kit = Kit::venue(db).await;
    let all = [
        Nobody,
        WrongLink,
        OtherLink,
        Clerk,
        OwnerWithoutCode,
        OwnerWithCode,
    ];
    assert!(walk(&kit, &all, |_| true).await > 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn fr_52_a_clerk_is_refused_every_action_of_the_owner(db: PgPool) {
    let kit = Kit::venue(db).await;
    let of_owner = |who| matches!(who, Who::Owner | Who::OwnerWithCode);
    assert!(walk(&kit, &[Clerk], of_owner).await > 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nfr_16_a_new_password_is_due_before_anything_else(db: PgPool) {
    let kit = Kit::venue(db).await;
    let ben = kit.sign_in("Ben").await;
    sqlx::query("update staff set password_set_at = '2027-01-01T00:00:00Z'")
        .execute(&kit.admin)
        .await
        .expect("old passwords");
    let hers = booked(&kit, "Ana Cruz", 2).await;
    for (method, path, _) in routes::all(&kit.app).list {
        let who = right(&method, path);
        if !matches!(
            who,
            Some(Who::Staff | Who::StaffFile | Who::StaffPasswordDue)
        ) {
            continue;
        }
        let request = kit
            .request(method, &filled(path, &hers), &ben, Uuid::now_v7())
            .body(Body::empty());
        let answer = kit.answer(request.expect("request")).await;
        let got_in = answer.extensions().get::<PastTheGuard>().is_some();
        assert_eq!(got_in, who == Some(Who::StaffPasswordDue), "{path}");
    }
}

/// Both venues count their people from 1 and have a Carla with the same number, so a number alone never helps.
#[sqlx::test(migrations = "../../migrations")]
async fn nfr_32_what_opens_one_venue_opens_nothing_at_another(db: PgPool) {
    let (first, second) = twins(db).await;
    let two = Two::of(first, second);
    for (home, other) in [(&two.first, &two.second), (&two.second, &two.first)] {
        let hers = booked(home, "Ana Cruz", 2).await;
        let (link, carla) = (As::Link(hers.link.clone()), home.sign_in("Carla").await);
        other.sign_in("Carla").await;
        for (path, who) in [("/api/booking", &link), ("/api/staff/me", &carla)] {
            let at_home = two.ask(home, Method::GET, path, who, Value::Null).await;
            assert_eq!(at_home.status(), StatusCode::OK, "{path} at home");
        }
        let before = everything(other).await;
        let mut refused = 0;
        for (method, path, _) in routes::all(&home.app).list {
            let Some(who) = right(&method, path) else {
                continue;
            };
            let Some(expected) = refusal(who, Nobody) else {
                continue;
            };
            let caller = if who == Who::BookingLink {
                &link
            } else {
                &carla
            };
            let what = format!("{method} {path}");
            let path = filled(path, &hers);
            let answer = two.ask(other, method, &path, caller, json!({})).await;
            let got_in = answer.extensions().get::<PastTheGuard>().is_some();
            assert!(!got_in, "{what} got past the guard of the other venue");
            assert_eq!(answer.status(), expected, "{what}");
            refused += 1;
        }
        assert!(refused > 50, "only {refused} addresses were asked");
        assert_eq!(before, everything(other).await, "something has changed");
    }
}
