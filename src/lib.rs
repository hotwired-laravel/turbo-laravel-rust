//! # Turbo for Laravel Rust
//!
//! [Turbo](https://turbo.hotwired.dev) for [Laravel Rust](https://laravel.com/rust) applications:
//! Turbo Streams, Turbo Frames, broadcasting over Reverb and Hotwire Native, with an API that reads
//! like the rest of your Rust code.
//!
//! Install the package by registering its service provider in `src/app.rs`:
//!
//! ```no_run
//! use laravel::Application;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(turbo::TurboServiceProvider);
//!     });
//! ```

#![warn(missing_docs)]

pub mod broadcast;
mod config;
mod middleware;
mod provider;
pub mod record;
mod request;
pub mod stream;
mod views;

pub use crate::broadcast::{PendingBroadcast, channel};
pub use crate::config::TurboConfig;
pub use crate::middleware::Middleware;
pub use crate::provider::TurboServiceProvider;
pub use crate::record::{DomId, dom_id};
pub use crate::request::RequestExt;
pub use crate::stream::{Content, Stream, Streams, Target, streams};

/// Lets templates identify a model: `dom_id(post)`, `dom_class(post)` and
/// `turbo_stream_from(post)`.
///
/// Write it above `#[model]`:
///
/// ```ignore
/// #[turbo::record_identifier]
/// #[model]
/// pub struct Post {
///     pub id: i64,
///     pub title: String,
/// }
/// ```
///
/// It adds `#[serde(tag = "$model")]` to the model, so its serialized form names its type, as
/// in `{"$model": "Post", "id": 42, ...}`, and registers the model's metadata for the template
/// helpers. The tag also appears in JSON and Inertia responses for the model.
pub use turbo_laravel_rust_macros::record_identifier;

#[doc(hidden)]
pub mod __private {
    pub use crate::record::__Record;
}
