//! Files that only the owner's key can open. What goes in is encrypted on the way, so nothing readable reaches the disk.

use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::process::Stdio;

use age::stream::StreamWriter;
use sha2::{Digest, Sha256};
use sqlx::ConnectOptions;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::{App, Problem};

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Self {
        Self::broken(&format!("file: {}", e.kind()))
    }
}

/// What `pg_restore` reads. Pictures do not get smaller by more work, and every pg_restore can read gzip.
pub const PACKED: [&str; 2] = ["--format=custom", "--compress=gzip:1"];
/// What `psql` reads, and a person too.
pub const AS_TEXT: [&str; 3] = ["--format=plain", "--no-owner", "--no-privileges"];
const PIECE: usize = 64 * 1024;

/// A file under way. Write into it, then `finish`.
pub struct Sealing(StreamWriter<Counted>);

/// A finished file, ready to be read from the start.
pub struct Sealed {
    pub file: File,
    pub bytes: i64,
    pub sha256: String,
}

struct Counted {
    file: File,
    bytes: i64,
    hash: Sha256,
}

impl Write for Counted {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        let taken = self.file.write(part)?;
        self.hash.update(&part[..taken]);
        self.bytes += taken as i64;
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Write for Sealing {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        self.0.write(part)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Sealing {
    pub fn start(app: &App) -> Result<Self, Problem> {
        let to = &app.settings.copy_public_key;
        let sealer = age::Encryptor::with_recipients(std::iter::once(to as &dyn age::Recipient))
            .map_err(|_| Problem::broken("copy: the public key does not work"))?;
        let counted = Counted {
            file: tempfile::tempfile()?,
            bytes: 0,
            hash: Sha256::new(),
        };
        Ok(Self(sealer.wrap_output(counted)?))
    }

    pub fn finish(self) -> io::Result<Sealed> {
        let mut done = self.0.finish()?;
        done.file.rewind()?;
        Ok(Sealed {
            file: done.file,
            bytes: done.bytes,
            sha256: hex(&done.hash.finalize()),
        })
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A copy by PostgreSQL's own program of what the open transaction `snapshot` sees. The tables in `empty` are in it
/// without their rows. Whoever stops waiting for it stops the program too.
pub async fn dump(
    app: &App,
    snapshot: &str,
    format: &[&str],
    empty: &[&str],
    into: &mut (impl Write + Send),
) -> Result<(), Problem> {
    let mut words = tempfile::tempfile()?;
    let without = empty
        .iter()
        .map(|table| format!("--exclude-table-data={table}"));
    let mut child = pg_dump(app)
        .args(["--no-password", "--snapshot", snapshot])
        .args(format)
        .args(without)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(words.try_clone()?)
        .kill_on_drop(true)
        .spawn()?;
    if let Some(mut out) = child.stdout.take() {
        let mut piece = vec![0; PIECE];
        loop {
            let read = out.read(&mut piece).await?;
            if read == 0 {
                break;
            }
            into.write_all(&piece[..read])?;
        }
    }
    if child.wait().await?.success() {
        return Ok(());
    }
    words.rewind()?;
    let mut why = String::new();
    words.take(500).read_to_string(&mut why)?;
    Err(Problem::broken(&format!("pg_dump: {why}")))
}

/// Where the database is goes into the environment of the program, because everyone on a computer can read arguments.
fn pg_dump(app: &App) -> Command {
    let at = app.db.connect_options().to_url_lossy();
    let mut program = Command::new("pg_dump");
    let plain = |text: &str| {
        percent_encoding::percent_decode_str(text)
            .decode_utf8_lossy()
            .into_owned()
    };
    program
        .env("PGHOST", at.host_str().unwrap_or("localhost"))
        .env("PGPORT", at.port().unwrap_or(5432).to_string())
        .env("PGUSER", plain(at.username()))
        .env("PGPASSWORD", plain(at.password().unwrap_or_default()))
        .env("PGDATABASE", plain(at.path().trim_start_matches('/')));
    program
}
