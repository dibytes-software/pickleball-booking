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
    /// Shows "Test copy" on every page.
    #[arg(long, env, default_value_t = false, action = clap::ArgAction::Set)]
    pub test_copy: bool,
    /// The test copy sends every email here instead of to people. Required there.
    #[arg(long, env, required_if_eq("test_copy", "true"))]
    pub mail_only_to: Option<String>,
    /// Opens /metrics.
    #[arg(long, env, hide_env_values = true, value_parser = Filled::new())]
    pub metrics_token: String,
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

impl Settings {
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
