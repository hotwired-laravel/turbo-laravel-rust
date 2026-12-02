//! [Hotwire Native](https://native.hotwired.dev): send a native app back, keep it where it is, or
//! refresh its screen after a form submission, while browsers follow your usual redirect.
//!
//! ```no_run
//! # mod posts { pub async fn index() {} }
//! use laravel::http::Redirect;
//! use turbo::Native;
//!
//! async fn store(native: Native) -> Redirect {
//!     native.recede_or(Redirect::route(posts::index, ())).with("status", "Post created.")
//! }
//! ```
//!
//! [`TurboServiceProvider`](crate::TurboServiceProvider) registers the routes the native app
//! intercepts: `/recede_historical_location`, `/resume_historical_location` and
//! `/refresh_historical_location`.

use std::convert::Infallible;

use laravel::axum::extract::FromRequestParts;
use laravel::http::header::{HeaderMap, LOCATION, USER_AGENT};
use laravel::http::{IntoResponse, Redirect};

/// The path the native app intercepts to pop the current screen.
pub const RECEDE_PATH: &str = "/recede_historical_location";
/// The path the native app intercepts to keep the current screen.
pub const RESUME_PATH: &str = "/resume_historical_location";
/// The path the native app intercepts to refresh the current screen.
pub const REFRESH_PATH: &str = "/refresh_historical_location";

/// Whether these headers come from a Hotwire Native app: its `User-Agent` contains
/// `Hotwire Native`, or `Turbo Native` for older apps.
pub(crate) fn is_native(headers: &HeaderMap) -> bool {
    headers
        .get(USER_AGENT)
        .and_then(|agent| agent.to_str().ok())
        .is_some_and(|agent| agent.contains("Hotwire Native") || agent.contains("Turbo Native"))
}

/// Whether the request comes from a Hotwire Native app, with redirects that send the app back,
/// keep it in place, or refresh it. Take it as a handler argument.
///
/// Each `*_or` method returns the given redirect to browsers. For the native app, it returns a
/// redirect to the matching historical location route instead, keeping the given redirect's query
/// string. Chain [`with`](Redirect::with) afterwards to flash data either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Native(bool);

impl Native {
    /// Whether the request comes from a Hotwire Native app.
    #[must_use]
    pub const fn is_native(self) -> bool {
        self.0
    }

    /// Pops the native app's screen, or sends browsers to `redirect`.
    pub fn recede_or(self, redirect: Redirect) -> Redirect {
        self.redirect(RECEDE_PATH, redirect)
    }

    /// Keeps the native app's screen as it is, or sends browsers to `redirect`.
    pub fn resume_or(self, redirect: Redirect) -> Redirect {
        self.redirect(RESUME_PATH, redirect)
    }

    /// Refreshes the native app's screen, or sends browsers to `redirect`.
    pub fn refresh_or(self, redirect: Redirect) -> Redirect {
        self.redirect(REFRESH_PATH, redirect)
    }

    fn redirect(self, path: &str, redirect: Redirect) -> Redirect {
        if !self.0 {
            return redirect;
        }

        let response = redirect.into_response();
        let query = response
            .headers()
            .get(LOCATION)
            .and_then(|location| location.to_str().ok())
            .and_then(|location| location.split_once('?'))
            .map(|(_, query)| query.split_once('#').map_or(query, |(query, _)| query))
            .filter(|query| !query.is_empty());

        match query {
            Some(query) => Redirect::to(format!("{path}?{query}")),
            None => Redirect::to(path),
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Native {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut laravel::axum::http::request::Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(is_native(&parts.headers)))
    }
}

/// `GET /recede_historical_location`, which the native app intercepts.
pub async fn recede() -> &'static str {
    "Going back..."
}

/// `GET /resume_historical_location`, which the native app intercepts.
pub async fn resume() -> &'static str {
    "Staying put..."
}

/// `GET /refresh_historical_location`, which the native app intercepts.
pub async fn refresh() -> &'static str {
    "Refreshing..."
}
