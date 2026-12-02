//! What `#[derive(turbo::Broadcasts)]` runs when a model is created, updated or deleted.
//!
//! The derive writes `#[listener]` functions in your crate that call these, so laravel discovers
//! them like any listener of yours.

use laravel::model::Model;
use laravel::view::{ViewData, view};
use serde::Serialize;

use crate::broadcast::Channel;
use crate::stream::{self, Stream};
use crate::{DomId, channel};

/// How a model broadcasts its changes, from its `#[broadcasts(..)]` options.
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

/// The partial that renders the model: `{table}.partials.{morph}`, as in
/// `comments.partials.comment`.
fn partial<M: Model>(options: &__Options) -> String {
    options.partial.map_or_else(
        || format!("{}.partials.{}", M::META.table, M::META.morph),
        str::to_owned,
    )
}

/// The model's partial, with the model under its morph name.
fn content<M: Model + Serialize>(model: &M, options: &__Options) -> laravel::Result<laravel::view::View> {
    let mut data = ViewData::new();
    data.insert(M::META.morph, model);

    Ok(view(partial::<M>(options), data))
}

/// Appends (or prepends) a new model's partial to the target.
#[doc(hidden)]
pub async fn __created<M: Model + Serialize>(model: &M, channel: Channel, options: __Options) -> laravel::Result<()> {
    let stream = if options.refresh {
        stream::refresh()
    } else {
        let target = options.target.unwrap_or(M::META.table);
        let content = content(model, &options)?;
        if options.prepend {
            stream::prepend(target, content)
        } else {
            stream::append(target, content)
        }
    };

    send(stream, channel).await
}

/// Replaces the model's element with its partial.
#[doc(hidden)]
pub async fn __updated<M: Model + Serialize>(model: &M, channel: Channel, options: __Options) -> laravel::Result<()> {
    let stream = if options.refresh {
        stream::refresh()
    } else {
        stream::replace(model.dom_id(), content(model, &options)?)
    };

    send(stream, channel).await
}

/// Removes the model's element.
#[doc(hidden)]
pub async fn __deleted<M: Model>(model: &M, channel: Channel, options: __Options) -> laravel::Result<()> {
    let stream = if options.refresh {
        stream::refresh()
    } else {
        stream::remove(model.dom_id())
    };

    send(stream, channel).await
}

async fn send(stream: Stream, channel: Channel) -> laravel::Result<()> {
    stream.broadcast_to(channel).await
}
