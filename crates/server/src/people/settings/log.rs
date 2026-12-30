//! The activity log on screen (FR-55). There is no address that changes an entry, and the database would refuse it.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use jiff::ToSpan;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::at_hour;
use serde::Deserialize;

use crate::activity::{LogLine, sentence};
use crate::bookings::{PAGE, Page};
use crate::error::{Asked, check};
use crate::{App, Problem};

/// What stands after the ? of the address. An empty value counts as none, as forms send it.
#[derive(Debug, Deserialize)]
pub struct Filter {
    from: Option<String>,
    to: Option<String>,
    who: Option<String>,
    /// A whole action such as "payment.approved", or what it is about: "payment".
    action: Option<String>,
    after: Option<String>,
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

/// Newest first.
pub async fn list(
    State(app): State<App>,
    Asked(filter): Asked<Filter>,
) -> Result<Json<Page<LogLine>>, Problem> {
    let mut wrong = BTreeMap::new();
    let mut day = |field, value: &Option<String>| {
        // The database knows no days as old as `Date` does.
        let day = filled(value).map(|typed| {
            let day = typed.parse::<Date>().ok().filter(|day| day.year() > 2000);
            day.ok_or("Choose a day")
        });
        check(&mut wrong, field, day.transpose()).flatten()
    };
    let from = day("from", &filter.from);
    let to = day("to", &filter.to);
    let after = filled(&filter.after).map(str::parse::<i64>).transpose();
    let after = check(
        &mut wrong,
        "after",
        after.map_err(|_| "Load the page again"),
    );
    if !wrong.is_empty() {
        return Err(Problem::fields(wrong));
    }
    let rows = sqlx::query!(
        r#"select l.id as "id!", l.at as "at!", l.who as "who!", l.action as "action!", b.code as "code?",
             l.old_value, l.new_value, l.reason
           from activity_log l left join booking b on b.id = l.booking_id
           where ($1::bigint is null or l.id < $1)
             and ($2::timestamptz is null or l.at >= $2) and ($3::timestamptz is null or l.at < $3)
             and ($4::text is null or l.who = $4)
             and ($5::text is null or l.action = $5 or split_part(l.action, '.', 1) = $5)
           order by l.id desc limit $6"#,
        after.flatten(),
        from.map(|day| at_hour(day, 0).to_sqlx()) as _,
        to.map(|day| at_hour(day.saturating_add(1.day()), 0).to_sqlx()) as _,
        filled(&filter.who),
        filled(&filter.action),
        PAGE as i64 + 1
    )
    .fetch_all(&app.db)
    .await?;
    let more = rows.len() > PAGE;
    let lines = rows.into_iter().take(PAGE).map(|r| LogLine {
        id: r.id,
        at: r.at.to_jiff(),
        who: r.who,
        sentence: sentence(&r.action, r.old_value.as_ref(), r.new_value.as_ref()),
        action: r.action,
        code: r.code,
        old_value: r.old_value,
        new_value: r.new_value,
        reason: r.reason,
    });
    let rows: Vec<_> = lines.collect();
    let next = rows.last().filter(|_| more).map(|line| line.id.to_string());
    Ok(Json(Page { rows, next }))
}
