//! Staff accounts (FR-51): the owner adds people, changes them and switches them off.

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::{Extension, Json};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rules::input::{self, Keyed};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::PgConnection;

use super::links::{Purpose, end_access, new_link, send_link};
use super::tell_owners;
use crate::activity::{self, By, Entry};
use crate::auth::Me;
use crate::error::broke_rule;
use crate::once::Once;
use crate::{App, Problem};

#[derive(Deserialize, Serialize)]
pub struct StaffRequest {
    name: String,
    email: String,
    role: String,
    active: bool,
}

/// The cleaned name and email, or a sentence for each wrong field.
fn read(form: &StaffRequest) -> Result<(String, Keyed), Problem> {
    let (name, email) = (input::name(&form.name), input::email(&form.email));
    let role = match form.role.as_str() {
        "clerk" | "owner" => Ok(()),
        _ => Err("Choose clerk or owner"),
    };
    let wrong: BTreeMap<_, _> = [
        ("name", name.as_ref().err()),
        ("email", email.as_ref().err()),
        ("role", role.as_ref().err()),
    ]
    .into_iter()
    .filter_map(|(field, fix)| Some((field, (*fix?).to_owned())))
    .collect();
    match (name, email) {
        (Ok(name), Ok(email)) if wrong.is_empty() => Ok((name, email)),
        _ => Err(Problem::fields(wrong)),
    }
}

fn email_taken(e: sqlx::Error) -> Problem {
    if broke_rule(&e, "staff_email_key_key") {
        super::sign_in::field("email", "Someone here has this email already")
    } else {
        e.into()
    }
}

/// POST /api/staff/settings/staff
pub async fn add(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    once: Once,
    Json(form): Json<StaffRequest>,
) -> Result<Json<Value>, Problem> {
    let now = app.clock.now();
    let (name, email) = read(&form)?;
    if !form.active {
        let fix = "A new person starts switched on";
        return Err(super::sign_in::field("active", fix));
    }
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &form).await? {
        return Ok(Json(answer));
    }
    let what = format!("{} added {name} as {}.", me.name, form.role);
    tell_owners(&mut tx, now, &what).await?;
    let id = insert(&mut tx, now, &name, &email, &form.role).await?;
    send_link(&app, &mut tx, now, (id, &email.value), Purpose::Invite).await?;
    let new = json!({"name": name, "email": email.value, "role": form.role});
    let change = ("staff.added", None, Some(new));
    let answer = finish(&mut tx, now, &me, &once, change).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

async fn insert(
    db: &mut PgConnection,
    now: Timestamp,
    name: &str,
    email: &Keyed,
    role: &str,
) -> Result<i32, Problem> {
    sqlx::query_scalar!(
        "insert into staff (name, email, email_key, role, created_at) values ($1, $2, $3, $4, $5) returning id",
        name,
        email.value,
        email.key,
        role,
        now.to_sqlx()
    )
    .fetch_one(db)
    .await
    .map_err(email_taken)
}

/// PUT /api/staff/settings/staff/{id}. Switching off and another role end the session and all links at once.
pub async fn change(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    Path(id): Path<i32>,
    once: Once,
    Json(form): Json<StaffRequest>,
) -> Result<Json<Value>, Problem> {
    let now = app.clock.now();
    let (name, email) = read(&form)?;
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &form).await? {
        return Ok(Json(answer));
    }
    keep_one_owner(&mut tx, id, &form).await?;
    let old = sqlx::query!(
        "select name, email, role, switched_off_at is null as \"active!\",
           password_hash is not null and (role = 'clerk' or totp_secret is not null) as \"ready!\"
         from staff where id = $1 for update",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(Problem::not_found)?;
    let was = json!({"name": old.name, "email": old.email, "role": old.role, "active": old.active});
    let is = json!({"name": name, "email": email.value, "role": form.role, "active": form.active});
    let (before, after) = differences(was, is);
    if after.is_empty() {
        let answer = settings(&mut tx).await?;
        let answer = once.after(&mut tx, &answer).await?;
        tx.commit().await?;
        return Ok(Json(answer));
    }
    let changed = |field: &str| after.contains_key(field);
    let (action, did) = match (changed("active"), form.active) {
        (true, true) => ("staff.switched_on", "switched on"),
        (true, false) => ("staff.switched_off", "switched off"),
        _ => ("staff.changed", "changed the account of"),
    };
    // Before the change, so that an owner who loses the right or gets another address hears of it too.
    let fields: Vec<&str> = after.keys().map(String::as_str).collect();
    let what = format!("{} {did} {} ({}).", me.name, old.name, fields.join(", "));
    tell_owners(&mut tx, now, &what).await?;
    sqlx::query!(
        "update staff set name = $2, email = $3, email_key = $4, role = $5,
           switched_off_at = case when $6 then null else coalesce(switched_off_at, $7) end,
           totp_secret = case when $5 = 'owner' then totp_secret end
         where id = $1",
        id,
        name,
        email.value,
        email.key,
        form.role,
        form.active,
        now.to_sqlx()
    )
    .execute(&mut *tx)
    .await
    .map_err(email_taken)?;
    if changed("active") || changed("role") {
        end_access(&mut tx, id).await?;
    } else if changed("email") {
        sqlx::query!("delete from staff_link where staff_id = $1", id)
            .execute(&mut *tx)
            .await?;
    }
    // Whoever cannot sign in as things stand now needs a link: a new owner sets up the authenticator app with it.
    let ready = old.ready && !(changed("role") && form.role == "owner");
    if form.active && !ready && (changed("active") || changed("role") || changed("email")) {
        send_link(&app, &mut tx, now, (id, &email.value), Purpose::Invite).await?;
    }
    let change = (action, Some(before.into()), Some(after.into()));
    let answer = finish(&mut tx, now, &me, &once, change).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

/// Someone who can sign in as owner has to remain. All owners are locked first, so that two of them cannot switch
/// each other off at the same moment.
async fn keep_one_owner(
    db: &mut PgConnection,
    id: i32,
    form: &StaffRequest,
) -> Result<(), Problem> {
    let owners = sqlx::query!(
        "select id, password_hash is not null and totp_secret is not null as \"ready!\"
         from staff where role = 'owner' and switched_off_at is null order by id for update"
    )
    .fetch_all(db)
    .await?;
    let stays = form.active && form.role == "owner";
    let is_one = owners.iter().any(|owner| owner.id == id);
    if is_one && !stays && !owners.iter().any(|owner| owner.id != id && owner.ready) {
        let message = "This is the only owner who can sign in. Add another owner first.";
        return Err(Problem::conflict("last_owner", message));
    }
    Ok(())
}

/// Only the fields that are not the same, before and after.
fn differences(was: Value, is: Value) -> (Map<String, Value>, Map<String, Value>) {
    let (Value::Object(was), Value::Object(is)) = (was, is) else {
        return Default::default();
    };
    let old = was.iter().filter(|(field, v)| is.get(*field) != Some(*v));
    let new = is.iter().filter(|(field, v)| was.get(*field) != Some(*v));
    let owned = |(field, v): (&String, &Value)| (field.clone(), v.clone());
    (old.map(owned).collect(), new.map(owned).collect())
}

/// POST /api/staff/settings/staff/{id}/invite. For an owner it also offers a new authenticator secret, which takes
/// the place of the old one when the link is used: the way back for an owner who lost the phone.
pub async fn invite(
    State(app): State<App>,
    Extension(me): Extension<Me>,
    Path(id): Path<i32>,
    once: Once,
) -> Result<Json<Value>, Problem> {
    let now = app.clock.now();
    let mut tx = app.db.begin().await?;
    if let Some(answer) = once.before(&mut tx, now, &()).await? {
        return Ok(Json(answer));
    }
    let person = sqlx::query!(
        "select name, email as \"email!\" from staff
         where id = $1 and switched_off_at is null and email is not null for update",
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(Problem::not_found)?;
    sqlx::query!("delete from staff_link where staff_id = $1", id)
        .execute(&mut *tx)
        .await?;
    send_link(&app, &mut tx, now, (id, &person.email), Purpose::Invite).await?;
    let what = format!("{} sent {} a new invitation.", me.name, person.name);
    tell_owners(&mut tx, now, &what).await?;
    let new = json!({"name": person.name, "email": person.email});
    let change = ("staff.invited", None, Some(new));
    let answer = finish(&mut tx, now, &me, &once, change).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

/// Writes the log, and answers with the settings as they are now.
async fn finish(
    db: &mut PgConnection,
    now: Timestamp,
    me: &Me,
    once: &Once,
    (action, old, new): (&'static str, Option<Value>, Option<Value>),
) -> Result<Value, Problem> {
    let answer = settings(db).await?;
    let entry = Entry {
        by: By::Staff(me),
        action,
        booking: None,
        old,
        new,
        reason: None,
    };
    activity::write(db, now, entry).await?;
    once.after(db, &answer).await
}

// TODO(settings): `people::settings::all`, once it is on main.
async fn settings(db: &mut PgConnection) -> Result<Value, Problem> {
    let staff = sqlx::query!(
        "select p.id, p.name, p.email, p.role, p.switched_off_at is null as \"active!\",
           p.password_hash is null as \"invited!\", s.last_used_at as \"seen?\"
         from staff p left join session s on s.staff_id = p.id order by p.id"
    )
    .fetch_all(db)
    .await?;
    let line = staff.into_iter().map(|p| {
        json!({"id": p.id, "name": p.name, "email": p.email, "role": p.role, "active": p.active,
            "invited": p.invited, "last_seen_at": p.seen.map(|t| t.to_jiff())})
    });
    Ok(json!({"staff": line.collect::<Vec<_>>()}))
}

/// The first owner of an empty system. Answers the invitation link, which is shown once and never saved. Run again
/// with the same email it makes a new link, as long as that owner has not set a password yet.
pub async fn first_owner(app: &App, name: &str, email: &str) -> Result<String, Problem> {
    let form = StaffRequest {
        name: name.to_owned(),
        email: email.to_owned(),
        role: "owner".to_owned(),
        active: true,
    };
    let now = app.clock.now();
    let (name, email) = read(&form)?;
    let mut tx = app.db.begin().await?;
    let owners = sqlx::query!(
        "select id, email_key, password_hash is null as \"waits!\" from staff where role = 'owner' for update"
    )
    .fetch_all(&mut *tx)
    .await?;
    let id = match owners.as_slice() {
        [] => {
            let id = insert(&mut tx, now, &name, &email, "owner").await?;
            let entry = Entry {
                by: By::System,
                action: "staff.added",
                booking: None,
                old: None,
                new: Some(json!({"name": name, "email": email.value, "role": "owner"})),
                reason: None,
            };
            activity::write(&mut tx, now, entry).await?;
            id
        }
        [one] if one.waits && one.email_key.as_ref() == Some(&email.key) => {
            sqlx::query!("delete from staff_link where staff_id = $1", one.id)
                .execute(&mut *tx)
                .await?;
            one.id
        }
        _ => {
            let message =
                "There is an owner already. Owners add other people on the page Settings.";
            return Err(Problem::conflict("owner_exists", message));
        }
    };
    let link = new_link(app, &mut tx, now, id, Purpose::Invite).await?;
    tx.commit().await?;
    Ok(link)
}
