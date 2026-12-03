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
mod broadcasts;
mod config;
mod install;
mod middleware;
pub mod native;
mod provider;
pub mod record;
mod request;
mod skills;
pub mod stream;
pub mod testing;
mod views;

pub use crate::broadcast::{PendingBroadcast, channel};
pub use crate::broadcasts::Broadcasting;
pub use crate::config::TurboConfig;
pub use crate::middleware::Middleware;
pub use crate::native::Native;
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
pub use turbo_laravel_macros::record_identifier;

#[doc(hidden)]
pub mod __private {
    pub use crate::broadcasts::{__Kind, __Options, __created, __deleted, __updated};
    pub use crate::record::__Record;
}

/// Broadcasts a model's changes to the pages subscribed to its channel, with laravel's
/// [model events](https://laravel.com/rust/docs/models#events).
///
/// ```ignore
/// #[turbo::broadcasts(to = Post)]    // the `post_id` column → posts.{post_id}
/// #[model]
/// pub struct Comment {
///     pub id: i64,
///     pub post_id: i64,
///     pub body: String,
/// }
/// ```
///
/// | Event | Stream | Listener |
/// | --- | --- | --- |
/// | `Created<Comment>` | `append` `comments.partials.comment` into `comments` | queued |
/// | `Updated<Comment>` | `replace` `comment_7` with the partial | queued |
/// | `Deleted<Comment>` | `remove` `comment_7` | after the commit |
///
/// The partial gets the model under its morph name, as `comment`. Queued listeners reload the
/// model, so the broadcast shows the latest row.
///
/// Options:
///
/// - `to = Parent`: broadcast on the parent's channel, `{parent table}.{parent_id}`, instead of
///   the model's own. `foreign_key = "author_id"` names another column.
/// - `partial = "comments.partials.card"`: another view.
/// - `target = "post_comments"`: the element a new model goes in, instead of the table's name.
/// - `action = prepend`: put a new model at the start of the target.
/// - `refresh`: send a `refresh` stream on every change instead.
/// - `public` or `presence`: the channel's visibility, instead of private.
/// - `manual`: don't broadcast on model events. The options still apply to [`Broadcasting`]'s
///   methods, as in `comment.broadcast_append().await?`.
///
/// Write it above `#[model]`. It identifies the model like [`record_identifier`], so `dom_id` and
/// `dom_class` work in templates (and the partial) without that attribute as well. Silence a change with
/// laravel's `.quietly()`, `delete_quietly()` or `model::without_events`.
pub use turbo_laravel_macros::broadcasts;

/// Compiles the snippets in `docs/` as doctests, so the documentation can't drift from the API.
#[cfg(doctest)]
mod docs {
    #[doc = include_str!("../docs/overview.md")]
    mod overview {}
    #[doc = include_str!("../docs/installation.md")]
    mod installation {}
    #[doc = include_str!("../docs/conventions.md")]
    mod conventions {}
    #[doc = include_str!("../docs/helpers.md")]
    mod helpers {}
    #[doc = include_str!("../docs/turbo-frames.md")]
    mod turbo_frames {}
    #[doc = include_str!("../docs/turbo-streams.md")]
    mod turbo_streams {}
    #[doc = include_str!("../docs/broadcasting.md")]
    mod broadcasting {}
    #[doc = include_str!("../docs/validation-response-redirects.md")]
    mod validation_response_redirects {}
    #[doc = include_str!("../docs/csrf.md")]
    mod csrf {}
    #[doc = include_str!("../docs/hotwire-native.md")]
    mod hotwire_native {}
    #[doc = include_str!("../docs/testing.md")]
    mod testing {}
}

/// Compiles the snippets in the skills' references, which agents copy from.
#[cfg(doctest)]
mod app_skills {
    #[doc = include_str!("../app-skills/turbo-basics/references/hotwire-native.md")]
    mod turbo_basics_hotwire_native {}
    #[doc = include_str!("../app-skills/turbo-basics/references/requests.md")]
    mod turbo_basics_requests {}
    #[doc = include_str!("../app-skills/turbo-basics/references/templates.md")]
    mod turbo_basics_templates {}
    #[doc = include_str!("../app-skills/turbo-broadcasting/references/broadcasting.md")]
    mod turbo_broadcasting_broadcasting {}
    #[doc = include_str!("../app-skills/turbo-broadcasting/references/model-broadcasting.md")]
    mod turbo_broadcasting_model_broadcasting {}
    #[doc = include_str!("../app-skills/turbo-drive/references/drive.md")]
    mod turbo_drive_drive {}
    #[doc = include_str!("../app-skills/turbo-frames/references/frames.md")]
    mod turbo_frames_frames {}
    #[doc = include_str!("../app-skills/turbo-streams/references/responses.md")]
    mod turbo_streams_responses {}
    #[doc = include_str!("../app-skills/turbo-testing/references/testing.md")]
    mod turbo_testing_testing {}
}
