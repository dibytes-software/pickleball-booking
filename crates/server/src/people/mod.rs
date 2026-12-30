//! The people who work here and what they set. `access` is about signing in, `settings` about the venue.

use crate::routes::Routes;

pub mod access;
pub mod settings;

pub use access::second_step;

pub fn routes(routes: Routes) -> Routes {
    settings::routes(access::routes(routes))
}
