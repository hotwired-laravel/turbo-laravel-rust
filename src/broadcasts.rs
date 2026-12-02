//! What `#[turbo::broadcasts]` runs when a model is created, updated or deleted.
//!
//! The attribute writes `#[listener]` functions in your crate that call these, so laravel discovers
//! them like any listener of yours.

use laravel::model::Model;
use laravel::view::{ViewData, view};
use serde::Serialize;

use crate::broadcast::{Channel, PendingBroadcast};
use crate::stream::{self, Target};
use crate::{DomId, channel};

/// How a model broadcasts its changes, from its `#[turbo::broadcasts(..)]` options.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct __Options {
    /// The view that renders the model, or `None` for `{table}.partials.{morph}`.
    pub partial: Option<&'static str>,
    /// The element a new model goes in, or `None` for the table's name.
    pub target: Option<&'static str>,
    /// Whether a new model goes at the start of the target instead of the end.
    pub prepend: bool,
    /// Whether to send a `refresh` stream on every change instead.
    pub refresh: bool,
    /// Who may subscribe to the channel.
    pub kind: __Kind,
}

/// The channel's visibility.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum __Kind {
    Private,
    Public,
    Presence,
}

impl __Kind {
    /// The channel, with this visibility.
    pub fn channel(self, name: String) -> Channel {
        match self {
            Self::Private => channel::private(name),
            Self::Public => channel::public(name),
            Self::Presence => channel::presence(name),
        }
    }
}

impl __Options {
    /// The options of a model without `#[turbo::broadcasts]`.
    pub const DEFAULT: Self = Self {
        partial: None,
        target: None,
        prepend: false,
        refresh: false,
        kind: __Kind::Private,
    };
}

/// Broadcasting a model's streams by hand, as `comment.broadcast_append().await?`.
///
/// `#[turbo::broadcasts]` and `#[turbo::record_identifier]` implement it. Each method builds a
/// [`PendingBroadcast`] from the model's partial, target and channel, so chain more configuration
/// before awaiting it:
///
/// ```ignore
/// use turbo::Broadcasting;
///
/// comment.broadcast_append().to_others().await?;
/// comment.broadcast_replace().to(&other_post).morph().await?;
/// comment.broadcast_action("highlight").attr("color", "yellow").await?;
/// ```
///
/// The defaults are those of `#[turbo::broadcasts]`, or, for a model that only has
/// `#[turbo::record_identifier]`: its own private channel (`{table}.{route key}`), the
/// `{table}.partials.{morph}` partial, and the table's name as the target of new models.
pub trait Broadcasting: Model + Serialize + Sized {
    #[doc(hidden)]
    fn __turbo_options() -> __Options;

    #[doc(hidden)]
    fn __turbo_channel(&self) -> Channel;

    /// Appends the model's partial to the target, the table's name by default.
    fn broadcast_append(&self) -> PendingBroadcast {
        stream::append(insert_target::<Self>(), content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Prepends the model's partial to the target, the table's name by default.
    fn broadcast_prepend(&self) -> PendingBroadcast {
        stream::prepend(insert_target::<Self>(), content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Inserts the model's partial before the `target` element.
    fn broadcast_before(&self, target: impl Into<Target>) -> PendingBroadcast {
        stream::before(target, content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Inserts the model's partial after the `target` element.
    fn broadcast_after(&self, target: impl Into<Target>) -> PendingBroadcast {
        stream::after(target, content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Replaces the model's element, by its `dom_id`, with its partial.
    fn broadcast_replace(&self) -> PendingBroadcast {
        stream::replace(self, content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Replaces the children of the model's element, by its `dom_id`, with its partial.
    fn broadcast_update(&self) -> PendingBroadcast {
        stream::update(self, content(self)).broadcast_to(self.__turbo_channel())
    }

    /// Removes the model's element, by its `dom_id`.
    fn broadcast_remove(&self) -> PendingBroadcast {
        stream::remove(self).broadcast_to(self.__turbo_channel())
    }

    /// Refreshes the pages subscribed to the model's channel.
    fn broadcast_refresh(&self) -> PendingBroadcast {
        stream::refresh().broadcast_to(self.__turbo_channel())
    }

    /// A custom stream action, for actions you add to Turbo's `StreamActions` in JavaScript. The
    /// target is the table's name for `append` and `prepend`, and the model's `dom_id` otherwise.
    /// It has no content: chain [`content`](PendingBroadcast::content) to add some.
    fn broadcast_action(&self, action: &str) -> PendingBroadcast {
        let target = if matches!(action, "append" | "prepend") {
            insert_target::<Self>().to_owned()
        } else {
            self.dom_id()
        };
        stream::action(action)
            .target(target)
            .broadcast_to(self.__turbo_channel())
    }
}

/// The element new models go in: the `target` option, or the table's name.
fn insert_target<M: Broadcasting>() -> &'static str {
    M::__turbo_options().target.unwrap_or(M::META.table)
}

/// The model's partial, `{table}.partials.{morph}` by default, with the model under its morph
/// name. It renders when the broadcast is awaited.
fn content<M: Broadcasting>(model: &M) -> laravel::view::View {
    let partial = M::__turbo_options().partial.map_or_else(
        || format!("{}.partials.{}", M::META.table, M::META.morph),
        str::to_owned,
    );
    let mut data = ViewData::new();
    data.insert(M::META.morph, model);

    view(partial, data)
}

/// Appends (or prepends) a new model's partial to the target.
#[doc(hidden)]
pub async fn __created<M: Broadcasting>(model: &M) -> laravel::Result<()> {
    let options = M::__turbo_options();
    if options.refresh {
        model.broadcast_refresh().await
    } else if options.prepend {
        model.broadcast_prepend().await
    } else {
        model.broadcast_append().await
    }
}

/// Replaces the model's element with its partial.
#[doc(hidden)]
pub async fn __updated<M: Broadcasting>(model: &M) -> laravel::Result<()> {
    if M::__turbo_options().refresh {
        model.broadcast_refresh().await
    } else {
        model.broadcast_replace().await
    }
}

/// Removes the model's element.
#[doc(hidden)]
pub async fn __deleted<M: Broadcasting>(model: &M) -> laravel::Result<()> {
    if M::__turbo_options().refresh {
        model.broadcast_refresh().await
    } else {
        model.broadcast_remove().await
    }
}
