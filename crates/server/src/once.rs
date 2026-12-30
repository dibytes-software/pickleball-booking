//! The same request sent twice has one effect (NFR-5). The first answer is saved in the transaction of the change.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Problem;

/// The Idempotency-Key of a request. Take it as an argument in every handler that changes something.
pub struct Once {
    id: Uuid,
    who_and_where: Sha256,
}

impl<S: Sync> FromRequestParts<S> for Once {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Problem> {
        let id = parts
            .headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
        let id = id.ok_or_else(|| {
            Problem::refused("key_missing", "The request has no Idempotency-Key.")
        })?;
        let mut hash = Sha256::new();
        for part in [parts.method.as_str(), parts.uri.path()] {
            hash.update(part);
            hash.update([0u8]);
        }
        for name in [header::AUTHORIZATION, header::COOKIE] {
            hash.update(
                parts
                    .headers
                    .get(name)
                    .map(|v| v.as_bytes())
                    .unwrap_or_default(),
            );
            hash.update([0u8]);
        }
        Ok(Self {
            id,
            who_and_where: hash,
        })
    }
}

impl Once {
    /// First thing in the transaction. Gives the saved answer if this request was done before.
    /// A second request with the same key waits here until the first one is done.
    pub async fn before(
        &self,
        db: &mut PgConnection,
        now: Timestamp,
        body: &impl Serialize,
    ) -> Result<Option<Value>, Problem> {
        let mut what = self.who_and_where.clone();
        what.update(serde_json::to_vec(body).map_err(|_| Problem::broken("body"))?);
        let what = what.finalize().to_vec();
        let new = sqlx::query!(
            "insert into request (key, what, created_at) values ($1, $2, $3) on conflict (key) do nothing",
            self.id,
            what,
            now.to_sqlx(),
        )
        .execute(&mut *db)
        .await?;
        if new.rows_affected() == 1 {
            return Ok(None);
        }
        let old = sqlx::query!("select what, answer from request where key = $1", self.id)
            .fetch_one(db)
            .await?;
        if old.what != what {
            let message =
                "This form was already sent with other details. Please load the page again.";
            return Err(Problem::conflict("other_request", message));
        }
        Ok(Some(old.answer.unwrap_or(Value::Null)))
    }

    /// Last thing before the commit.
    pub async fn after(
        &self,
        db: &mut PgConnection,
        answer: &impl Serialize,
    ) -> Result<Value, Problem> {
        let answer = serde_json::to_value(answer).map_err(|_| Problem::broken("answer"))?;
        sqlx::query!(
            "update request set answer = $2 where key = $1",
            self.id,
            answer
        )
        .execute(db)
        .await?;
        Ok(answer)
    }
}
