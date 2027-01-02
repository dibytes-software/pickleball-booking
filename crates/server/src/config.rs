//! Settings from the environment. The program stops at start and names every required one that is missing.

use clap::builder::NonEmptyStringValueParser as Filled;

/// No `Debug` on purpose: most of these are secrets.
#[derive(clap::Args, Clone)]
#[command(next_help_heading = "Settings")]
pub struct Settings {
    /// The app's own login, which owns nothing: role booking_app.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub database_url: String,
    /// Address of the site as people type it, without a slash at the end.
    #[arg(long, env, value_parser = Filled::new())]
    pub public_url: String,
    /// 32 random bytes in base64. Encrypts the authenticator secrets of the owners.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub secret_key: String,
    /// Only while SECRET_KEY is being replaced: the key before. The app then seals everything anew at start.
    #[arg(long, env, hide_env_values = true)]
    pub secret_key_before: Option<String>,
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub resend_api_key: String,
    /// Signs the delivery reports.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub resend_webhook_secret: String,
    /// The one address that emails come from.
    #[arg(long, env, value_parser = Filled::new())]
    pub mail_from: String,
    #[arg(long, env, default_value = "https://api.resend.com")]
    pub resend_url: String,
    /// This is the copy for trying things out: no email goes to other people.
    #[arg(long, env, default_value_t = false, action = clap::ArgAction::Set)]
    pub test_copy: bool,
    /// The test copy sends every email here instead of to people. Required there.
    #[arg(long, env, required_if_eq("test_copy", "true"))]
    pub mail_only_to: Option<String>,
    /// Opens the page /staff/first, which makes the first owner of this installation or lets a locked-out one back in.
    /// Without it that page lets nobody in.
    #[arg(long, env, hide_env_values = true, value_parser = long_enough)]
    pub setup_code: Option<String>,
    /// Opens /metrics.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub metrics_token: String,
    /// Where the copies go: the S3 address of the storage outside Railway. "file:///folder" in tests.
    #[arg(long, env, value_parser = Filled::new())]
    pub copy_endpoint: String,
    #[arg(long, env, value_parser = Filled::new())]
    pub copy_bucket: String,
    /// A key for this one bucket.
    #[arg(long, env, value_parser = Filled::new())]
    pub copy_key_id: String,
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub copy_key_secret: String,
    /// A bucket of its own at the same storage, from which an owner fetches "Download everything". That file is not
    /// sealed. Without this bucket the app sends it itself.
    #[arg(long, env)]
    pub download_bucket: Option<String>,
    /// A key for that bucket only.
    #[arg(long, env)]
    pub download_key_id: Option<String>,
    #[arg(long, env, hide_env_values = true)]
    pub download_key_secret: Option<String>,
    /// Closes the copies: age1pq1… The key that opens them stays with the owner and never comes here.
    #[arg(long, env)]
    pub copy_public_key: age::pq::Recipient,
    /// Three addresses of the watcher, one for each signal. Whoever knows one can send false signals.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub watch_hourly_copy_url: String,
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub watch_nightly_check_url: String,
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub watch_emails_url: String,
    #[arg(long, env, default_value_t = 8080)]
    pub port: u16,
    /// The header in which the host reports the visitor's address. A visitor cannot set it.
    #[arg(long, env, default_value = "x-real-ip")]
    pub client_address_header: String,
    /// Fingerprints that differ in fewer cells than this count as the same picture.
    #[arg(long, env, default_value_t = 25)]
    pub same_picture_limit: u32,
    /// Raises the limits per connection for the load test. Ignored on the live site.
    #[arg(long, env, default_value_t = 1)]
    pub limit_factor: u32,
}

/// Nobody may find it by trying. An empty one is none.
fn long_enough(code: &str) -> Result<String, &'static str> {
    let code = code.trim();
    if code.is_empty() || code.len() >= 16 {
        Ok(code.to_owned())
    } else {
        Err("it needs at least 16 signs")
    }
}

impl Settings {
    /// Bucket, key and secret for downloads. None when nothing is set; an empty one is none. Never the bucket of the
    /// copies: the key of the computer in the Philippines opens all of that one.
    pub fn downloads(&self) -> Result<Option<[&str; 3]>, &'static str> {
        let own = [
            &self.download_bucket,
            &self.download_key_id,
            &self.download_key_secret,
        ]
        .map(|value| value.as_deref().unwrap_or_default().trim());
        if own == [""; 3] {
            Ok(None)
        } else if own.contains(&"") {
            Err(
                "DOWNLOAD_BUCKET, DOWNLOAD_KEY_ID and DOWNLOAD_KEY_SECRET belong together: set all of them or none",
            )
        } else if own[0] == self.copy_bucket.trim() {
            Err("DOWNLOAD_BUCKET has to be another bucket than COPY_BUCKET")
        } else {
            Ok(Some(own))
        }
    }

    /// How many times higher the limits per connection are than the rules say: once, except on the test copy and in
    /// the program that is built for browser tests.
    pub fn limits_times(&self) -> u32 {
        self.times(cfg!(feature = "test-clock"))
    }

    pub(crate) fn times(&self, test_program: bool) -> u32 {
        if self.test_copy || test_program {
            self.limit_factor.max(1)
        } else {
            1
        }
    }
}
