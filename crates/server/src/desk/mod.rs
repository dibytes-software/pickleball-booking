//! The counter. `payments` is about money, `counter` about courts and people.

use crate::routes::Routes;

pub mod counter;
pub mod payments;

pub fn routes(routes: Routes) -> Routes {
    counter::routes(payments::routes(routes))
}
