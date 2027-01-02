//! Blocks: hours nobody can book, and what they do to the bookings they hit.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use rules::{DiscountKind, Money, SelectionProblem, input};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::not_possible;
use crate::activity::{self, By, Entry};
use crate::auth::{self, Me};
use crate::bookings::{self, BookingLine, PAGE, Page};
use crate::error::{Asked, At, Sent, check};
use crate::mail::{self, Letter};
use crate::once::Once;
use crate::{App, Problem, venue};

const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// Longer is a typing mistake, and every hour is a row.
const MOST_DAYS: i64 = 366;

/// `BlockLookRequest` in web/src/lib/api.ts: some courts for some time.
#[derive(Clone, Deserialize, Serialize)]
pub struct Area {
    court_ids: Vec<i32>,
    starts_at: Timestamp,
    ends_at: Timestamp,
}

impl Area {
    fn checked(&self) -> Result<Self, Problem> {
        let mut wrong = BTreeMap::new();
        let mut court_ids = self.court_ids.clone();
        court_ids.sort_unstable();
        court_ids.dedup();
        if court_ids.is_empty() {
            wrong.insert("court_ids", "Choose at least one court".to_owned());
        }
        // Manila is a whole number of hours away from UTC.
        let on_the_hour = |at: Timestamp| at.as_nanosecond() % HOUR.as_nanos() == 0;
        if !on_the_hour(self.starts_at) {
            wrong.insert("starts_at", "Choose a full hour".to_owned());
        }
        let long = self.ends_at.duration_since(self.starts_at);
        if !on_the_hour(self.ends_at) {
            wrong.insert("ends_at", "Choose a full hour".to_owned());
        } else if long < HOUR {
            let fix = "Choose an end after the start";
            wrong.insert("ends_at", fix.to_owned());
        } else if long > SignedDuration::from_hours(24 * MOST_DAYS) {
            wrong.insert("ends_at", "A block lasts a year at most".to_owned());
        }
        if !wrong.is_empty() {
            return Err(Problem::fields(wrong));
        }
        Ok(Self { court_ids, ..*self })
    }

    /// A new block: courts that are in use, and nothing that is over. The hour that is running can still be closed.
    async fn for_a_new_block(
        &self,
        db: &mut PgConnection,
        now: Timestamp,
    ) -> Result<Self, Problem> {
        let area = self.checked()?;
        if now.duration_since(area.starts_at) >= HOUR {
            let fix = SelectionProblem::Ended.to_string();
            return Err(Problem::fields([("starts_at", fix)].into()));
        }
        let courts = venue::courts(db).await?;
        let in_use = |id: &i32| courts.iter().any(|court| court.id == *id);
        if !area.court_ids.iter().all(in_use) {
            let fix = "Choose courts that are in use".to_owned();
            return Err(Problem::fields([("court_ids", fix)].into()));
        }
        Ok(area)
    }

    fn hours(&self) -> Vec<Timestamp> {
        let next = |hour: &Timestamp| hour.checked_add(HOUR).ok();
        let hours = std::iter::successors(Some(self.starts_at), next);
        hours.take_while(|hour| *hour < self.ends_at).collect()
    }

    fn holds(&self, other: &Self) -> bool {
        self.starts_at <= other.starts_at
            && other.ends_at <= self.ends_at
            && other.court_ids.iter().all(|id| self.court_ids.contains(id))
    }

    /// For the log.
    async fn in_words(&self, db: &mut PgConnection) -> sqlx::Result<Value> {
        let courts = sqlx::query_scalar!(
            "select name from court where id = any($1) order by position, id",
            &self.court_ids
        )
        .fetch_all(db)
        .await?;
        Ok(json!({"courts": courts, "starts": self.starts_at, "ends": self.ends_at}))
    }
}

/// A booking that a block takes hours from.
struct Hit {
    booking: BookingLine,
    lost: Vec<Timestamp>,
    kept: Vec<Timestamp>,
    /// What goes to To settle, payment by payment.
    owed: Vec<(Uuid, Money)>,
}

impl Hit {
    fn to_settle(&self) -> Money {
        rules::two_places(self.owed.iter().map(|(_, amount)| *amount).sum())
    }
}

/// `BlockHits` in web/src/lib/api.ts.
#[derive(Serialize)]
pub struct BlockHits {
    hits: Vec<HitLine>,
    total: Money,
    seen: String,
}

#[derive(Serialize)]
struct HitLine {
    booking: BookingLine,
    hours_lost: usize,
    to_settle: Money,
}

impl BlockHits {
    fn of(hits: &[Hit]) -> Self {
        let line = |hit: &Hit| HitLine {
            booking: hit.booking.clone(),
            hours_lost: hit.lost.len(),
            to_settle: hit.to_settle(),
        };
        // Whatever would do something else to somebody makes another `seen`.
        let effect = |hit: &Hit| json!([hit.booking.code, hit.lost, hit.to_settle()]);
        let effects: Value = hits.iter().map(effect).collect();
        Self {
            hits: hits.iter().map(line).collect(),
            total: rules::two_places(hits.iter().map(Hit::to_settle).sum()),
            seen: auth::as_text(&auth::hash(&effects.to_string())),
        }
    }
}

/// Every hold, payment to check and booking with an hour in this area, in order of time. Always three questions to the
/// database.
async fn hits(db: &mut PgConnection, now: Timestamp, area: &Area) -> sqlx::Result<Vec<Hit>> {
    let rows = sqlx::query!(
        r#"select l.booking_id, l.starts_at, l.price, b.discount_kind,
             (l.court_id = any($1) and l.starts_at >= $2 and l.starts_at < $3) as "lost!"
           from booking b join booking_line l on l.booking_id = b.id and l.lost_at is null
           where b.id in (select h.booking_id from court_hour h
                          where h.court_id = any($1) and h.starts_at >= $2 and h.starts_at < $3)
             and (b.state <> 'held' or b.hold_ends_at > $4)
           order by b.starts_at, b.court_id, b.id, l.starts_at"#,
        &area.court_ids,
        area.starts_at.to_sqlx(),
        area.ends_at.to_sqlx(),
        now.to_sqlx(),
    )
    .fetch_all(&mut *db)
    .await?;
    let each: Vec<_> = rows.chunk_by(|a, b| a.booking_id == b.booking_id).collect();
    let ids: Vec<_> = each.iter().map(|hours| hours[0].booking_id).collect();
    // What the venue still has of each payment and is not on the list yet.
    let money = sqlx::query!(
        r#"select p.booking_id, p.id, coalesce(p.amount_arrived, p.amount_due) - p.refunded_total - coalesce(
             (select sum(t.amount) from to_settle t where t.payment_id = p.id and t.closed_at is null), 0) as "left!"
           from payment p where p.booking_id = any($1) order by p.sent_at, p.id"#,
        &ids
    )
    .fetch_all(&mut *db)
    .await?;
    let lines = bookings::lines(db, &ids).await?;
    let hit = each.into_iter().zip(lines).map(|(hours, booking)| {
        let kind: Option<DiscountKind> = hours[0]
            .discount_kind
            .as_deref()
            .and_then(|word| word.parse().ok());
        let had: Money = hours.iter().map(|h| h.price).sum();
        let keeps: Money = hours.iter().filter(|h| !h.lost).map(|h| h.price).sum();
        let mut lost_price = rules::part_lost(&rules::amounts(had, kind), keeps, kind).total;
        let mut owed = Vec::new();
        for payment in money.iter().filter(|p| p.booking_id == booking.id) {
            let part = lost_price.min(payment.left);
            if part > Money::ZERO {
                owed.push((payment.id, part));
                lost_price -= part;
            }
        }
        let starts = |lost: bool| -> Vec<Timestamp> {
            let hours = hours.iter().filter(|h| h.lost == lost);
            hours.map(|h| h.starts_at.to_jiff()).collect()
        };
        Hit {
            lost: starts(true),
            kept: starts(false),
            owed,
            booking,
        }
    });
    Ok(hit.collect())
}

/// POST /api/staff/blocks/look. Changes nothing.
pub async fn look(
    State(app): State<App>,
    Sent(area): Sent<Area>,
) -> Result<Json<BlockHits>, Problem> {
    let mut db = app.db.acquire().await?;
    let now = app.clock.now();
    let area = area.for_a_new_block(&mut db, now).await?;
    Ok(Json(BlockHits::of(&hits(&mut db, now, &area).await?)))
}

/// `BlockRequest` in web/src/lib/api.ts.
#[derive(Deserialize, Serialize)]
pub struct BlockRequest {
    #[serde(flatten)]
    area: Area,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    seen: String,
}

/// `Block` in web/src/lib/api.ts.
#[derive(Clone, Serialize)]
pub struct Block {
    id: Uuid,
    #[serde(flatten)]
    area: Area,
    reason: String,
    by: String,
}

/// POST /api/staff/blocks
pub async fn make(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Sent(form): Sent<BlockRequest>,
) -> Result<Json<Value>, Problem> {
    let mut wrong = BTreeMap::new();
    let reason = check(&mut wrong, "reason", input::block_reason(&form.reason));
    let reason = reason.ok_or_else(|| Problem::fields(wrong))?;
    let area = form.area.checked()?;
    bookings::sweep(&app).await?;
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, app.clock.now(), &form).await? {
        return Ok(Json(answer));
    }
    let locked = lock_everything(&mut tx, &area).await?;
    // The clock counts from here, because another block may have had its turn until now.
    let now = app.clock.now();
    let area = area.for_a_new_block(&mut tx, now).await?;
    let hits = hits(&mut tx, now, &area).await?;
    let shown = BlockHits::of(&hits);
    let new = hits.iter().any(|hit| !locked.contains(&hit.booking.id));
    if new || shown.seen != form.seen {
        tx.rollback().await?;
        let message = "The bookings in this time have changed. Please look at the list again.";
        return Err(Problem::conflict("hits_changed", message).with_data(shown));
    }
    let block = Block {
        id: Uuid::now_v7(),
        area,
        reason,
        by: me.name.clone(),
    };
    save(&mut tx, now, &me, &block).await?;
    take_over(&mut tx, &block).await?;
    for hit in &hits {
        close_court(&mut tx, now, hit, &block.reason).await?;
    }
    write_log(&mut tx, now, &me, &block, &hits).await?;
    let answer = once.after(&mut tx, &block).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

/// After this nobody else can take or free an hour until the block stands: first the bookings in order of id, then the
/// court hours as a whole. Whoever is about to take one of them finishes first, or finds the block. A booking that came
/// in between the two steps is not in the answer.
async fn lock_everything(db: &mut PgConnection, area: &Area) -> sqlx::Result<Vec<Uuid>> {
    one_block_at_a_time(db).await?;
    let ids = sqlx::query_scalar!(
        "select id from booking where id in (select h.booking_id from court_hour h
           where h.court_id = any($1) and h.starts_at >= $2 and h.starts_at < $3) order by id for update",
        &area.court_ids,
        area.starts_at.to_sqlx(),
        area.ends_at.to_sqlx(),
    )
    .fetch_all(&mut *db)
    .await?;
    sqlx::query("lock table court_hour in share row exclusive mode")
        .execute(db)
        .await?;
    Ok(ids)
}

/// Two blocks can cover the same hour, and then one has to know about the other.
async fn one_block_at_a_time(db: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("lock table block in share row exclusive mode")
        .execute(db)
        .await?;
    Ok(())
}

async fn save(db: &mut PgConnection, now: Timestamp, me: &Me, block: &Block) -> sqlx::Result<()> {
    sqlx::query!(
        "insert into block (id, court_ids, starts_at, ends_at, reason, made_at, made_by)
         values ($1, $2, $3, $4, $5, $6, $7)",
        block.id,
        &block.area.court_ids,
        block.area.starts_at.to_sqlx(),
        block.area.ends_at.to_sqlx(),
        block.reason,
        now.to_sqlx(),
        me.id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The hours of the bookings go to the block, and so does every free hour. An hour that another block has stays there.
async fn take_over(db: &mut PgConnection, block: &Block) -> sqlx::Result<()> {
    let area = &block.area;
    sqlx::query!(
        "update court_hour set booking_id = null, block_id = $1
         where court_id = any($2) and starts_at >= $3 and starts_at < $4 and booking_id is not null",
        block.id,
        &area.court_ids,
        area.starts_at.to_sqlx(),
        area.ends_at.to_sqlx()
    )
    .execute(&mut *db)
    .await?;
    let hours: Vec<_> = area.hours().iter().map(|hour| hour.to_sqlx()).collect();
    sqlx::query!(
        "insert into court_hour (starts_at, court_id, block_id)
         select h, c, $1 from unnest($2::timestamptz[]) h cross join unnest($3::int[]) c order by 1, 2
         on conflict do nothing",
        block.id,
        &hours,
        &area.court_ids
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A hold ends. A booking or a payment to check keeps the hours that are left; without any it has no court. The money
/// for the lost hours goes to To settle, and the player gets an email.
async fn close_court(
    db: &mut PgConnection,
    now: Timestamp,
    hit: &Hit,
    reason: &str,
) -> Result<(), Problem> {
    let booking = hit.booking.id;
    if hit.booking.state == "held" {
        sqlx::query!(
            "update booking set state = 'ran_out', closed_by_venue = true where id = $1",
            booking
        )
        .execute(&mut *db)
        .await?;
        return Ok(bookings::free_hours(db, booking).await?);
    }
    let lost: Vec<_> = hit.lost.iter().map(|hour| hour.to_sqlx()).collect();
    // The same moment stands on the entry of To settle, so that the hours and their money find each other.
    sqlx::query!(
        "update booking_line set lost_at = $2 where booking_id = $1 and starts_at = any($3)",
        booking,
        now.to_sqlx(),
        &lost
    )
    .execute(&mut *db)
    .await?;
    let (payments, amounts): (Vec<Uuid>, Vec<Money>) = hit.owed.iter().copied().unzip();
    sqlx::query!(
        "insert into to_settle (id, booking_id, payment_id, why, amount, created_at)
         select gen_random_uuid(), $1, payment, 'closed_court', amount, $2
         from unnest($3::uuid[], $4::numeric[]) as owed(payment, amount)",
        booking,
        now.to_sqlx(),
        &payments,
        &amounts
    )
    .execute(&mut *db)
    .await?;
    let email = sqlx::query_scalar!(
        "update booking set starts_at = coalesce($2, starts_at), ends_at = coalesce($3, ends_at),
           state = case when $2::timestamptz is null then 'no_court' else state end,
           closed_by_venue = closed_by_venue or $2::timestamptz is null
         where id = $1 returning email",
        booking,
        hit.kept.first().map(|hour| hour.to_sqlx()),
        hit.kept.last().map(|hour| (*hour + HOUR).to_sqlx()),
    )
    .fetch_one(&mut *db)
    .await?;
    if let Some(to) = &email {
        let letter = Letter {
            kind: "closed_court",
            to,
            booking: Some(booking),
            data: json!({"reason": reason, "hours": hit.lost}),
            ..Default::default()
        };
        mail::queue(db, now, letter).await?;
    }
    Ok(())
}

/// One entry for the block, and one for each booking, which its history shows.
async fn write_log(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    block: &Block,
    hits: &[Hit],
) -> sqlx::Result<()> {
    let mut words = block.area.in_words(db).await?;
    words["bookings_hit"] = json!(hits.len());
    words["to_settle"] = json!(BlockHits::of(hits).total);
    let entry = |action, booking, old, new| Entry {
        by: By::Staff(me),
        action,
        booking,
        old,
        new: Some(new),
        reason: Some(&block.reason),
    };
    activity::write(db, now, entry("block.made", None, None, words)).await?;
    for hit in hits {
        let state = match hit.booking.state.as_str() {
            "held" => "ran_out",
            _ if hit.kept.is_empty() => "no_court",
            same => same,
        };
        let old = json!({"state": hit.booking.state});
        let new = json!({"state": state, "hours": hit.lost, "to_settle": hit.to_settle()});
        let entry = entry("court.closed", Some(hit.booking.id), Some(old), new);
        activity::write(db, now, entry).await?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct After {
    after: Option<Uuid>,
}

/// GET /api/staff/blocks?after= — running and coming ones, the next one first.
pub async fn list(
    State(app): State<App>,
    Asked(asked): Asked<After>,
) -> Result<Json<Page<Block>>, Problem> {
    let mut rows = not_over(&app, asked.after, None).await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let last = rows.last().filter(|_| more);
    let next = last.map(|block| block.id.to_string());
    Ok(Json(Page { rows, next }))
}

/// GET /api/staff/blocks/{id}, as long as it runs or is coming.
pub async fn one(State(app): State<App>, At(id): At<Uuid>) -> Result<Json<Block>, Problem> {
    let block = not_over(&app, None, Some(id)).await?.pop();
    block.map(Json).ok_or_else(Problem::not_found)
}

/// Running and coming blocks, the next one first: one more than a page after this one, or only the one with this id.
async fn not_over(app: &App, after: Option<Uuid>, id: Option<Uuid>) -> sqlx::Result<Vec<Block>> {
    let rows = sqlx::query!(
        "select k.id, k.court_ids, k.starts_at, k.ends_at, k.reason, s.name as by
         from block k join staff s on s.id = k.made_by
         where k.removed_at is null and k.ends_at > $1 and ($4::uuid is null or k.id = $4)
           and ($2::uuid is null or (k.starts_at, k.id) > (select a.starts_at, a.id from block a where a.id = $2))
         order by k.starts_at, k.id limit $3",
        app.clock.now().to_sqlx(),
        after,
        PAGE as i64 + 1,
        id
    )
    .fetch_all(&app.db)
    .await?;
    let block = rows.into_iter().map(|k| Block {
        id: k.id,
        area: Area {
            court_ids: k.court_ids,
            starts_at: k.starts_at.to_jiff(),
            ends_at: k.ends_at.to_jiff(),
        },
        reason: k.reason,
        by: k.by,
    });
    Ok(block.collect())
}

/// PUT /api/staff/blocks/{id}. Shorter or fewer courts, never more: a bigger one needs a look at what it hits.
pub async fn change(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
    Sent(form): Sent<Area>,
) -> Result<Json<Value>, Problem> {
    let area = form.checked()?;
    let mut tx = app.db.begin().await?;
    let now = app.clock.now();
    if let Some(answer) = once.before(&mut tx, now, &form).await? {
        return Ok(Json(answer));
    }
    let before = standing(&mut tx, id).await?;
    if !before.area.holds(&area) {
        let message =
            "A block can only get smaller. Make a second one for more time or more courts.";
        return Err(Problem::refused("bigger", message));
    }
    sqlx::query!(
        "update block set court_ids = $2, starts_at = $3, ends_at = $4 where id = $1",
        id,
        &area.court_ids,
        area.starts_at.to_sqlx(),
        area.ends_at.to_sqlx()
    )
    .execute(&mut *tx)
    .await?;
    let (old, new) = (
        before.area.in_words(&mut tx).await?,
        area.in_words(&mut tx).await?,
    );
    let block = Block { area, ..before };
    free_outside(&mut tx, id, &block.area).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "block.changed",
        booking: None,
        old: Some(old),
        new: Some(new),
        reason: Some(&block.reason),
    };
    activity::write(&mut tx, now, entry).await?;
    let answer = once.after(&mut tx, &block).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

/// DELETE /api/staff/blocks/{id}. Its hours are free again. Bookings it hit do not come back by themselves.
pub async fn remove(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    At(id): At<Uuid>,
    once: Once,
) -> Result<StatusCode, Problem> {
    let mut tx = app.db.begin().await?;
    let now = app.clock.now();
    if once.before(&mut tx, now, &()).await?.is_some() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let block = standing(&mut tx, id).await?;
    sqlx::query!(
        "update block set removed_at = $2 where id = $1",
        id,
        now.to_sqlx()
    )
    .execute(&mut *tx)
    .await?;
    let nothing = Area {
        court_ids: Vec::new(),
        ..block.area
    };
    free_outside(&mut tx, id, &nothing).await?;
    let entry = Entry {
        by: By::Staff(&me),
        action: "block.removed",
        booking: None,
        old: Some(block.area.in_words(&mut tx).await?),
        new: None,
        reason: Some(&block.reason),
    };
    activity::write(&mut tx, now, entry).await?;
    once.after(&mut tx, &Value::Null).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The block as it stands, while no other block changes.
async fn standing(db: &mut PgConnection, id: Uuid) -> Result<Block, Problem> {
    one_block_at_a_time(db).await?;
    let k = sqlx::query!(
        "select k.court_ids, k.starts_at, k.ends_at, k.reason, k.removed_at, s.name as by
         from block k join staff s on s.id = k.made_by where k.id = $1",
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(Problem::not_found)?;
    if k.removed_at.is_some() {
        return Err(not_possible("This block was already removed."));
    }
    Ok(Block {
        id,
        area: Area {
            court_ids: k.court_ids,
            starts_at: k.starts_at.to_jiff(),
            ends_at: k.ends_at.to_jiff(),
        },
        reason: k.reason,
        by: k.by,
    })
}

/// Frees the hours of a block that lie outside of this area. Hours that another block covers too go over to that one.
async fn free_outside(db: &mut PgConnection, block: Uuid, area: &Area) -> sqlx::Result<()> {
    sqlx::query!(
        "update court_hour h set block_id = k.id from block k
         where h.block_id = $1 and k.id <> $1 and k.removed_at is null and h.court_id = any(k.court_ids)
           and h.starts_at >= k.starts_at and h.starts_at < k.ends_at",
        block
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "delete from court_hour where block_id = $1
           and not (court_id = any($2) and starts_at >= $3 and starts_at < $4)",
        block,
        &area.court_ids,
        area.starts_at.to_sqlx(),
        area.ends_at.to_sqlx()
    )
    .execute(db)
    .await?;
    Ok(())
}
