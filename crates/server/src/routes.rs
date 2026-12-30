//! Every address of the server with who may call it. The guard sits here and nowhere else, and a test walks through
//! the same list with every kind of visitor (NFR-16).

use axum::Router;
use axum::extract::{Request, State};
use axum::handler::Handler;
use axum::http::{HeaderValue, Method, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::Response;
use axum::routing::{MethodFilter, on};

use crate::{App, Problem, auth};

/// Who may call an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Everyone,
    /// A player with the link of one booking. The handler gets `Extension<auth::Linked>`.
    BookingLink,
    /// Clerk or owner. The handler gets `Extension<auth::Me>`, as for all below.
    Staff,
    /// The same, also while a new password is due.
    StaffPasswordDue,
    Owner,
    /// The owner with a fresh code from the authenticator app.
    OwnerWithCode,
    /// A caller that proves itself inside the handler: delivery reports, counters, staff links.
    Checked,
}

pub struct Routes {
    app: App,
    pub router: Router<App>,
    pub list: Vec<(Method, &'static str, Who)>,
}

impl Routes {
    pub fn on<H, T>(mut self, who: Who, method: Method, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, App>,
        T: 'static,
    {
        let filter = MethodFilter::try_from(method.clone()).expect("a usual method");
        let guarded =
            on(filter, handler).route_layer(from_fn_with_state((self.app.clone(), who), guard));
        self.router = self.router.route(path, guarded);
        self.list.push((method, path, who));
        self
    }
}

async fn guard(
    State((app, who)): State<(App, Who)>,
    mut request: Request,
    next: Next,
) -> Result<Response, Problem> {
    match who {
        Who::Everyone | Who::Checked => {}
        Who::BookingLink => {
            let linked = auth::linked_booking(&app, request.headers()).await?;
            request.extensions_mut().insert(linked);
        }
        Who::Staff | Who::StaffPasswordDue | Who::Owner | Who::OwnerWithCode => {
            let me = auth::signed_in(&app, request.headers()).await?;
            if me.password_due && who != Who::StaffPasswordDue {
                return Err(auth::password_due());
            }
            if matches!(who, Who::Owner | Who::OwnerWithCode) && !me.is_owner() {
                return Err(auth::not_allowed());
            }
            if who == Who::OwnerWithCode {
                crate::people::second_step(&app, &me, request.headers()).await?;
            }
            request.extensions_mut().insert(me);
        }
    }
    let mut response = next.run(request).await;
    // Private data is never stored on the way. A public picture sets its own header.
    response
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    Ok(response)
}

/// All addresses of the app.
pub fn all(app: &App) -> Routes {
    let routes = Routes {
        app: app.clone(),
        router: Router::new(),
        list: Vec::new(),
    };
    let routes = crate::public::routes(routes);
    let routes = crate::desk::routes(routes);
    let routes = crate::sales::routes(routes);
    let routes = crate::people::routes(routes);
    let routes = crate::mail::routes(routes);
    let routes = crate::copies::routes(routes);
    let routes = crate::observe::routes(routes);
    #[cfg(feature = "test-clock")]
    let routes = routes.on(Who::Everyone, Method::POST, "/test/clock", set_clock);
    routes
}

/// {"at": moment, "runs": bool}. Only in the program for tests.
#[cfg(feature = "test-clock")]
async fn set_clock(State(app): State<App>, axum::Json(to): axum::Json<TestClock>) {
    if to.runs {
        app.clock.run_from(to.at);
    } else {
        app.clock.freeze(to.at);
    }
}

#[cfg(feature = "test-clock")]
#[derive(serde::Deserialize)]
struct TestClock {
    at: jiff::Timestamp,
    runs: bool,
}
