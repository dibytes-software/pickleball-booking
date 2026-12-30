//! What players see and do: free hours, holds, the private booking page, proof.

use crate::routes::Routes;
use crate::{App, Problem};

pub fn routes(routes: Routes) -> Routes {
    routes
}

/// Frees the hours of holds that ran out. Nobody has to wait for this: a new hold frees them itself.
pub async fn free_ran_out(_app: &App) -> Result<(), Problem> {
    Ok(())
}
