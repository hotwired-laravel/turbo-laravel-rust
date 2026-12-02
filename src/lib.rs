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

mod config;
mod middleware;
mod provider;
mod request;
pub mod stream;

pub use crate::config::TurboConfig;
pub use crate::middleware::Middleware;
pub use crate::provider::TurboServiceProvider;
pub use crate::request::RequestExt;
pub use crate::stream::{Content, Stream, Streams, Target, streams};
