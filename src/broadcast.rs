//! Broadcasting streams to the pages that subscribe with `turbo_stream_from`, over laravel's
//! [broadcasting](laravel::broadcast) and Reverb.
//!
//! Every stream has a [`broadcast_to`](crate::Stream::broadcast_to) that returns a
//! [`PendingBroadcast`] to await:
//!
//! ```no_run
//! # use laravel::model::model;
//! # #[model] pub struct Post { pub id: i64 }
//! # async fn example(post: Post) -> laravel::Result<()> {
//! use turbo::{channel, stream};
//!
//! stream::append("comments", "Hi").broadcast_to(&post).to_others().await?;   // private-posts.42
//! stream::refresh().broadcast_to(channel::public(&post)).await?;              // posts.42
//! stream::remove("flash").broadcast_to("dashboard").await?;                    // private-dashboard
//! # Ok(()) }
//! ```

use std::future::{Future, IntoFuture};
use std::pin::Pin;

use laravel::model::Model;

use crate::middleware::REQUEST_ID;
use crate::stream::{Content, Stream, Target};

/// The name streams are broadcast under, which the `turbo-echo-stream-source` element listens for
/// as `.turbo.stream`. Like laravel's one-off broadcasts, such as `export.progress`, it's a dotted
/// name rather than an event struct, since no listeners run.
pub const EVENT_NAME: &str = "turbo.stream";

/// Who may subscribe to a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    /// Anyone.
    Public,
    /// Users that `routes/channels.rs` authorizes.
    Private,
    /// Users that `routes/channels.rs` authorizes, who also see each other.
    Presence,
}

/// A channel to broadcast on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    kind: ChannelKind,
    name: String,
}

impl Channel {
    /// The channel's name, without a `private-` or `presence-` prefix.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Who may subscribe.
    #[must_use]
    pub const fn kind(&self) -> ChannelKind {
        self.kind
    }
}

/// Something that names a channel: a model (`{table}.{route key}`) or a name. A private channel
/// unless [`channel::public`] or [`channel::presence`] wraps it.
pub trait IntoChannel {
    /// The private channel.
    fn into_channel(self) -> Channel;
}

impl IntoChannel for Channel {
    fn into_channel(self) -> Channel {
        self
    }
}

impl IntoChannel for &str {
    fn into_channel(self) -> Channel {
        Channel {
            kind: ChannelKind::Private,
            name: self.to_owned(),
        }
    }
}

impl IntoChannel for String {
    fn into_channel(self) -> Channel {
        Channel {
            kind: ChannelKind::Private,
            name: self,
        }
    }
}

/// A model's channel: `{table}.{route key}`, as in `posts.42`, which laravel binds to the model in
/// `channel.private("posts.{post}", …)`.
impl<M: Model> IntoChannel for &M {
    fn into_channel(self) -> Channel {
        Channel {
            kind: ChannelKind::Private,
            name: format!("{}.{}", M::META.table, route_key(self)),
        }
    }
}

/// The value of the model's route key: its key, or the column `route_key` names.
fn route_key<M: Model>(model: &M) -> String {
    use laravel::db::Value;

    let key = || M::META.key.get(model).to_string();
    if M::META.route_key == M::META.key.name() {
        return key();
    }

    let Some(field) = M::META.columns.iter().find(|field| field.name == M::META.route_key) else {
        return key();
    };
    match (field.value)(model) {
        Value::Text(Some(text)) => text.into_owned(),
        Value::SmallInteger(Some(number)) => number.to_string(),
        Value::Integer(Some(number)) => number.to_string(),
        Value::BigInteger(Some(number)) => number.to_string(),
        Value::UnsignedInteger(Some(number)) => number.to_string(),
        Value::Uuid(Some(uuid)) => uuid.to_string(),
        Value::Ulid(Some(ulid)) => ulid.to_string(),
        _ => key(),
    }
}

/// One or more channels to broadcast on.
pub trait IntoChannels {
    /// The channels.
    fn into_channels(self) -> Vec<Channel>;
}

impl<T: IntoChannel> IntoChannels for T {
    fn into_channels(self) -> Vec<Channel> {
        vec![self.into_channel()]
    }
}

impl<T: IntoChannel, const N: usize> IntoChannels for [T; N] {
    fn into_channels(self) -> Vec<Channel> {
        self.into_iter().map(IntoChannel::into_channel).collect()
    }
}

impl<T: IntoChannel> IntoChannels for Vec<T> {
    fn into_channels(self) -> Vec<Channel> {
        self.into_iter().map(IntoChannel::into_channel).collect()
    }
}

/// Channels that aren't private.
pub mod channel {
    use super::{Channel, ChannelKind, IntoChannel};

    /// A public channel, which anyone may subscribe to.
    pub fn public(channel: impl IntoChannel) -> Channel {
        Channel {
            kind: ChannelKind::Public,
            ..channel.into_channel()
        }
    }

    /// A presence channel.
    pub fn presence(channel: impl IntoChannel) -> Channel {
        Channel {
            kind: ChannelKind::Presence,
            ..channel.into_channel()
        }
    }

    /// A private channel, which is what models and names are already.
    pub fn private(channel: impl IntoChannel) -> Channel {
        Channel {
            kind: ChannelKind::Private,
            ..channel.into_channel()
        }
    }
}

/// Where a `refresh` stream's `request-id` comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RequestId {
    /// The request being handled, if it sent one.
    Current,
    /// This one, or none.
    Given(Option<String>),
}

/// A stream on its way to channels, which [`Stream::broadcast_to`] returns. Configure it by
/// chaining, then await it to send.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// use turbo::{channel, stream};
///
/// stream::append("comments", "Hi")
///     .broadcast_to("dashboard")
///     .to(channel::presence("room.1"))
///     .target("messages")
///     .attr("data-kind", "chat")
///     .to_others()
///     .cancel_if(false)
///     .await?;
/// # Ok(()) }
/// ```
///
/// The stream renders when it's awaited, and laravel delivers it through a queued job, after the
/// database transaction commits.
#[must_use = "a broadcast is sent only when it's awaited"]
pub struct PendingBroadcast {
    stream: Stream,
    channels: Vec<Channel>,
    to_others: bool,
    now: bool,
    cancelled: bool,
    request_id: RequestId,
}

impl Stream {
    /// Broadcasts the stream to the pages subscribed to these channels.
    ///
    /// ```no_run
    /// # use laravel::model::model;
    /// # #[model] pub struct Post { pub id: i64 }
    /// # async fn example(post: Post) -> laravel::Result<()> {
    /// use turbo::stream;
    ///
    /// stream::remove("comment_7").broadcast_to(&post).await?;
    /// # Ok(()) }
    /// ```
    pub fn broadcast_to(self, channels: impl IntoChannels) -> PendingBroadcast {
        PendingBroadcast {
            stream: self,
            channels: channels.into_channels(),
            to_others: false,
            now: false,
            cancelled: false,
            request_id: RequestId::Current,
        }
    }
}

impl PendingBroadcast {
    /// Broadcasts on these channels instead.
    pub fn to(mut self, channels: impl IntoChannels) -> Self {
        self.channels = channels.into_channels();
        self
    }

    /// Changes the stream's action, such as `prepend` or a custom action.
    pub fn action(mut self, action: &str) -> Self {
        self.stream = self.stream.with_action(action);
        self
    }

    /// Changes the element the stream changes, replacing any target or targets set before.
    pub fn target(mut self, target: impl Into<Target>) -> Self {
        self.stream = self.stream.target(target);
        self
    }

    /// Changes the stream to every element that matches a CSS selector, replacing any target or
    /// targets set before.
    pub fn targets(mut self, selector: &str) -> Self {
        self.stream = self.stream.targets(selector);
        self
    }

    /// Changes what the stream puts on the page: a view, such as a partial, [`Html`] or text.
    ///
    /// [`Html`]: laravel::view::Html
    pub fn content(mut self, content: impl Into<Content>) -> Self {
        self.stream = self.stream.content(content);
        self
    }

    /// Adds an attribute to the `<turbo-stream>` element, replacing one of the same name.
    pub fn attr(mut self, name: &str, value: impl Into<String>) -> Self {
        self.stream = self.stream.attr(name, value);
        self
    }

    /// Morphs the changed elements instead of replacing them: `method="morph"`.
    pub fn morph(mut self) -> Self {
        self.stream = self.stream.morph();
        self
    }

    /// Keeps the scroll position when the page refreshes: `scroll="preserve"`.
    pub fn preserve_scroll(mut self) -> Self {
        self.stream = self.stream.preserve_scroll();
        self
    }

    /// Doesn't send the broadcast: awaiting it does nothing.
    pub fn cancel(self) -> Self {
        self.cancel_if(true)
    }

    /// Doesn't send the broadcast when `condition` holds.
    pub fn cancel_if(mut self, condition: bool) -> Self {
        self.cancelled |= condition;
        self
    }

    /// Leaves out the browser that sent the current request, by its `X-Socket-Id`.
    pub fn to_others(mut self) -> Self {
        self.to_others = true;
        self
    }

    /// Publishes right away instead of through a queued job, without waiting for the database
    /// transaction to commit.
    pub fn now(mut self) -> Self {
        self.now = true;
        self
    }

    /// Sets the `request-id` of a `refresh` stream. By default it's the current request's
    /// `X-Turbo-Request-Id`, so the page that made the change doesn't refresh itself; `None`
    /// refreshes every page.
    pub fn request_id(mut self, id: Option<impl Into<String>>) -> Self {
        self.request_id = RequestId::Given(id.map(Into::into));
        self
    }

    fn stream(&self) -> Stream {
        let stream = self.stream.clone();
        if stream.action_name() != "refresh" || stream.has_attr("request-id") {
            return stream;
        }

        let id = match &self.request_id {
            RequestId::Current => laravel::context::get_hidden::<String>(REQUEST_ID),
            RequestId::Given(id) => id.clone(),
        };
        match id {
            Some(id) => stream.attr("request-id", id),
            None => stream,
        }
    }
}

#[derive(serde::Serialize)]
struct Payload {
    message: String,
}

impl IntoFuture for PendingBroadcast {
    type Output = laravel::Result<()>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            if self.cancelled {
                return Ok(());
            }

            let message = self.stream().render()?.into_string();

            for channel in self.channels {
                let pending = match channel.kind {
                    ChannelKind::Public => laravel::broadcast::public(channel.name),
                    ChannelKind::Private => laravel::broadcast::private(channel.name),
                    ChannelKind::Presence => laravel::broadcast::presence(channel.name),
                };
                let payload = Payload {
                    message: message.clone(),
                };
                let mut send = if self.now {
                    pending.send_now(EVENT_NAME, payload)
                } else {
                    pending.send(EVENT_NAME, payload)
                };
                if self.to_others {
                    send = send.to_others();
                }
                send.await?;
            }

            Ok(())
        })
    }
}
