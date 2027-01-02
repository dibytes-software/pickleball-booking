//! The place outside Railway where copies lie: one folder for each copy, such as `hourly/2027-03-03T1705`. Those of the
//! first venue lie at the top, those of each other venue in a folder with its name.
//! In it are encrypted files and `about.json`, which is not encrypted, says what the files hold, and comes last.
//! A folder without it is a copy that was cut off.
//! Downloads for an owner, which are not encrypted, lie in a bucket of their own.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use axum::http::Method;
use futures_util::TryStreamExt;
use jiff_sqlx::ToSqlx;
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::buffered::BufWriter;
use object_store::local::LocalFileSystem;
use object_store::path::Path;
use object_store::prefix::PrefixStore;
use object_store::signer::Signer;
use object_store::{Attribute, Attributes, ObjectStore, ObjectStoreExt, PutMode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

use super::seal::{Sealed, hex};
use crate::config::Settings;
use crate::{App, Problem};

/// Raised when the files or this description change. ops/restore.sh and ops/fetch-nightly.ps1 read it.
const FORMAT: u32 = 1;

/// Which ends of the log a restore has taken away (restored.rs). It lies here and not in the database, because whoever
/// can change the log could change it there too.
const TAKEN_AWAY: &str = "restored.json";

/// For so long a link opens a file that lies there.
const LINK_OPENS: Duration = Duration::from_secs(60 * 60);
const PIECE: usize = 1024 * 1024;

pub type Tables = BTreeMap<String, Table>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub rows: i64,
    /// Changes when anything in any row changes.
    pub digest: String,
}

/// The newest entry of the activity log when a copy was made. Whoever has the login of the database can delete the
/// end of the log or calculate it anew, but cannot reach this.
#[derive(Debug, Serialize, Deserialize)]
pub struct LogEnd {
    pub id: i64,
    pub chain: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct About {
    pub format: u32,
    pub kind: String,
    pub period: String,
    /// The address of its venue, so that nobody restores one venue over another. Copies from before 1.1.0 have none.
    #[serde(default)]
    pub venue: String,
    pub made_at: jiff::Timestamp,
    /// The version of the app that made it.
    pub version: String,
    pub tables: Tables,
    #[serde(default)]
    pub log: Option<LogEnd>,
    pub files: Vec<Listed>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Listed {
    pub name: String,
    pub bytes: i64,
    pub sha256: String,
}

pub struct Store(Arc<dyn ObjectStore>);

/// A file that grows at its end, as somebody sees it who reads it meanwhile. `whole` changes with every piece and says
/// true after the last one. When its other end is gone before that, the file never becomes whole.
pub struct Growing {
    pub file: File,
    pub whole: watch::Receiver<bool>,
}

async fn send(mut from: Growing, there: &mut BufWriter) -> std::io::Result<()> {
    let mut piece = vec![0; PIECE];
    loop {
        let whole = *from.whole.borrow_and_update();
        let read = from.file.read(&mut piece)?;
        if read > 0 {
            there.write_all(&piece[..read]).await?;
        } else if whole {
            return there.shutdown().await;
        } else {
            let given_up = |_| std::io::ErrorKind::UnexpectedEof;
            from.whole.changed().await.map_err(given_up)?;
        }
    }
}

/// "hourly/2027-03-03T1705/about.json" is of "2027-03-03T1705".
fn period_of(at: &Path) -> Option<String> {
    at.parts().nth(1).map(|p| p.as_ref().to_owned())
}

impl From<object_store::Error> for Problem {
    /// The answer of the storage can quote the key, so only the kind of trouble is logged.
    fn from(e: object_store::Error) -> Self {
        use object_store::Error::*;
        Self::broken(match e {
            NotFound { .. } => "storage: not found",
            PermissionDenied { .. } | Unauthenticated { .. } => "storage: the key was refused",
            AlreadyExists { .. } => "storage: there already",
            _ => "storage: no useful answer",
        })
    }
}

impl Store {
    /// Gives a venue only what is its own.
    pub fn open(app: &App) -> Result<Self, Problem> {
        let of = &app.settings;
        Self::at(app, [&of.copy_bucket, &of.copy_key_id, &of.copy_key_secret])
    }

    /// Where downloads for an owner lie. None without a bucket for them.
    pub fn downloads(app: &App) -> Result<Option<Self>, Problem> {
        let own = app.settings.downloads().map_err(Problem::broken)?;
        own.map(|own| Self::at(app, own)).transpose()
    }

    fn at(app: &App, own: [&str; 3]) -> Result<Self, Problem> {
        let all = Self::all(&app.settings, own)?;
        if app.name.is_empty() {
            return Ok(Self(all));
        }
        Ok(Self(Arc::new(PrefixStore::new(all, &*app.name))))
    }

    fn all(settings: &Settings, own: [&str; 3]) -> Result<Arc<dyn ObjectStore>, Problem> {
        if let Some(folder) = settings.copy_endpoint.strip_prefix("file://") {
            return Ok(Arc::new(LocalFileSystem::new_with_prefix(folder)?));
        }
        Ok(Arc::new(Self::bucket(settings, own)?))
    }

    fn bucket(settings: &Settings, [name, id, secret]: [&str; 3]) -> Result<AmazonS3, Problem> {
        let bucket = AmazonS3Builder::new()
            .with_endpoint(&settings.copy_endpoint)
            .with_bucket_name(name)
            .with_region("auto")
            .with_access_key_id(id)
            .with_secret_access_key(secret)
            // Only a test on one computer has an address without encryption.
            .with_allow_http(settings.copy_endpoint.starts_with("http://"))
            .build()?;
        Ok(bucket)
    }

    /// Puts a download for an owner there while it is still being written, and gives the link from which a browser fetches
    /// it. None without a bucket for downloads, or when the storage is a folder on this computer: no link leads there.
    pub async fn lend(
        app: &App,
        (period, name): (&str, &str),
        from: Growing,
        within: Duration,
    ) -> Result<Option<String>, Problem> {
        let own = app.settings.downloads().map_err(Problem::broken)?;
        let Some(own) = own.filter(|_| !app.settings.copy_endpoint.starts_with("file://")) else {
            return Ok(None);
        };
        let store = Self::at(app, own)?.0;
        let to = Path::from(format!("{}/{period}/{name}", super::DOWNLOAD));
        let about = Attributes::from_iter([
            (Attribute::ContentType, "application/zip".to_owned()),
            (
                Attribute::ContentDisposition,
                format!("attachment; filename=\"{name}\""),
            ),
        ]);
        let mut there = BufWriter::new(store.clone(), to.clone()).with_attributes(about);
        let sent = tokio::time::timeout(within, send(from, &mut there)).await;
        if !matches!(sent, Ok(Ok(()))) {
            // Nobody waits for this, and a storage that is away would take minutes. R2 deletes parts itself after a week.
            // What is being finished cannot be stopped any more: it ends first, and then the file goes.
            tokio::spawn(async move {
                let _ = there.abort().await;
                let _ = there.shutdown().await;
                store.delete(&to).await.map_err(Problem::from)
            });
            return Err(Problem::broken("storage: a download did not get there"));
        }
        let to = match &*app.name {
            "" => to,
            venue => Path::from(format!("{venue}/{to}")),
        };
        let bucket = Self::bucket(&app.settings, own)?;
        let link = bucket.signed_url(Method::GET, &to, LINK_OPENS).await?;
        Ok(Some(link.into()))
    }

    /// Puts one copy there and notes it in the database. A tax archive that is there already stays as it is.
    pub async fn keep(
        &self,
        app: &App,
        (kind, period): (&str, &str),
        (tables, log): (Tables, Option<LogEnd>),
        files: Vec<(&str, Sealed)>,
    ) -> Result<(), Problem> {
        let mut listed = Vec::new();
        for (name, sealed) in files {
            // The check sum in the name keeps two tries at the same copy apart.
            let name = format!("{}-{name}.age", &sealed.sha256[..12]);
            let to = Path::from(format!("{kind}/{period}/{name}"));
            let mut writer = BufWriter::new(self.0.clone(), to);
            tokio::io::copy(&mut tokio::fs::File::from_std(sealed.file), &mut writer).await?;
            writer.shutdown().await?;
            listed.push(Listed {
                name,
                bytes: sealed.bytes,
                sha256: sealed.sha256,
            });
        }
        let about = About {
            format: FORMAT,
            kind: kind.into(),
            period: period.into(),
            venue: app.settings.public_url.clone(),
            made_at: app.clock.now(),
            version: env!("CARGO_PKG_VERSION").into(),
            tables,
            log,
            files: listed,
        };
        let text = serde_json::to_vec_pretty(&about).map_err(|_| Problem::broken("copy: json"))?;
        let mode = match kind {
            super::TAX_ARCHIVE => PutMode::Create,
            _ => PutMode::Overwrite,
        };
        let to = Path::from(format!("{kind}/{period}/about.json"));
        match self.0.put_opts(&to, text.into(), mode.into()).await {
            Ok(_) | Err(object_store::Error::AlreadyExists { .. }) => {}
            Err(e) => return Err(e.into()),
        }
        self.note(app, kind, period).await
    }

    /// Notes in the database what really lies there.
    async fn note(&self, app: &App, kind: &str, period: &str) -> Result<(), Problem> {
        let (about, sha256) = self.about(kind, period).await?;
        sqlx::query!(
            "insert into copy_made (kind, period, object_name, bytes, sha256, row_counts, made_at)
             values ($1, $2, $3, $4, $5, $6, $7)",
            kind,
            period,
            format!("{kind}/{period}/about.json"),
            about.files.iter().map(|f| f.bytes).sum::<i64>(),
            &sha256,
            serde_json::to_value(&about.tables).map_err(|_| Problem::broken("copy: json"))?,
            about.made_at.to_sqlx(),
        )
        .execute(&app.db)
        .await?;
        Ok(())
    }

    /// The description of a copy, and its own check sum.
    pub async fn about(&self, kind: &str, period: &str) -> Result<(About, Vec<u8>), Problem> {
        let at = Path::from(format!("{kind}/{period}/about.json"));
        let text = self.0.get(&at).await?.bytes().await?;
        let about = serde_json::from_slice(&text)
            .map_err(|_| Problem::broken("copy: the description cannot be read"))?;
        Ok((about, Sha256::digest(&text).to_vec()))
    }

    /// The end of the log in every hourly and nightly copy that is there, each with the name of the copy.
    pub async fn log_ends(&self) -> Result<Vec<(String, LogEnd)>, Problem> {
        let mut ends = Vec::new();
        for kind in [super::HOURLY, super::NIGHTLY] {
            let all: Vec<_> = self.0.list(Some(&Path::from(kind))).try_collect().await?;
            let whole = all
                .iter()
                .filter(|o| o.location.filename() == Some("about.json"));
            for period in whole.filter_map(|o| period_of(&o.location)) {
                let end = self.about(kind, &period).await?.0.log;
                ends.extend(end.map(|end| (format!("{kind}/{period}"), end)));
            }
        }
        Ok(ends)
    }

    /// The chains of the entries that a restore has taken away. Copies from before it may still end with them.
    pub async fn taken_away(&self) -> Result<Vec<String>, Problem> {
        let found = match self.0.get(&Path::from(TAKEN_AWAY)).await {
            Err(object_store::Error::NotFound { .. }) => return Ok(Vec::new()),
            other => other?,
        };
        serde_json::from_slice(&found.bytes().await?)
            .map_err(|_| Problem::broken("copy: restored.json cannot be read"))
    }

    pub async fn note_taken_away(&self, chains: &[&str]) -> Result<(), Problem> {
        let text = serde_json::to_vec(chains).map_err(|_| Problem::broken("copy: json"))?;
        self.0.put(&Path::from(TAKEN_AWAY), text.into()).await?;
        Ok(())
    }

    /// The check sum of a file as it lies there now. None if it is gone.
    pub async fn sha256(
        &self,
        kind: &str,
        period: &str,
        name: &str,
    ) -> Result<Option<String>, Problem> {
        let at = Path::from(format!("{kind}/{period}/{name}"));
        let found = match self.0.get(&at).await {
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            other => other?,
        };
        let mut hash = Sha256::new();
        let mut parts = found.into_stream();
        while let Some(part) = parts.try_next().await? {
            hash.update(&part);
        }
        Ok(Some(hex(&hash.finalize())))
    }

    /// Deletes the copies of this kind from before `first_kept`. The names of periods sort by time.
    pub async fn forget(&self, app: &App, kind: &str, first_kept: &str) -> Result<(), Problem> {
        let all: Vec<_> = self.0.list(Some(&Path::from(kind))).try_collect().await?;
        for old in all
            .iter()
            .filter(|o| period_of(&o.location).is_some_and(|p| p.as_str() < first_kept))
        {
            self.0.delete(&old.location).await?;
        }
        sqlx::query!(
            "delete from copy_made where kind = $1 and period < $2",
            kind,
            first_kept
        )
        .execute(&app.db)
        .await?;
        Ok(())
    }
}
