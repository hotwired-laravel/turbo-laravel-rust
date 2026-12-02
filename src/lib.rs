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
mod provider;
pub mod stream;

pub use crate::config::TurboConfig;
pub use crate::provider::TurboServiceProvider;
pub use crate::stream::{Content, Stream, Streams, Target, streams};
