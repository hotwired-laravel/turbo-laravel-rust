# Broadcasting streams

## Subscribing

```jinja
{{ turbo_stream_from(post) }}                {# private-posts.42 #}
{{ turbo_stream_from(post, type="public") }} {# posts.42 #}
{{ turbo_stream_from(post, type="presence") }}
{{ turbo_stream_from("dashboard") }}         {# private-dashboard #}
```

The model must be identified (`#[turbo::record_identifier]` or `#[turbo::broadcasts]`). The element needs the frontend `turbo:install` sets up: Turbo, Echo configured for Reverb, and the `turbo-echo-stream-source` element.

## Authorizing channels

Private and presence channels need a callback in `src/routes/channels.rs`, with model binding:

```rust,no_run
use laravel::broadcast::Channels;
use laravel::prelude::*;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64, pub published: bool }

pub fn routes(channel: &mut Channels) {
    channel.private("posts.{post}", post);
}

async fn post(post: Post) -> bool {
    post.published
}
```

Take `Authenticated<User>` as an argument to check the user, as laravel's broadcasting guide shows. A callback that returns `true` lets guests subscribe too.

## Broadcasting a stream

```rust,no_run
use laravel::view::{data, view};
use turbo::{channel, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64 }
# async fn example(post: Post, comment: Comment) -> laravel::Result<()> {

stream::append("comments", view("comments.partials.comment", data! { comment }))
    .broadcast_to(&post)                                              // private-posts.42
    .await?;
stream::remove(&comment).broadcast_to(channel::public(&post)).await?; // posts.42
stream::refresh().broadcast_to(channel::presence(&post)).await?;      // presence-posts.42
stream::update("stats", "42").broadcast_to("dashboard").await?;       // private-dashboard
stream::refresh().broadcast_to([&post]).await?;                       // several channels: an array or a Vec
# Ok(()) }
```

## Configuring the pending broadcast

```rust,no_run
use turbo::{channel, stream};
# async fn example(is_draft: bool) -> laravel::Result<()> {

stream::append("messages", "Hi")
    .broadcast_to("room.1")
    .to(channel::presence("room.1")) // other channels
    .action("prepend")               // another action
    .target("messages")              // or .targets(".messages")
    .content("Hello")                // other content
    .attr("data-kind", "chat")
    .morph()
    .to_others()                     // not to the browser that sent the request
    .now()                           // publish right away, not through the queue after the commit
    .cancel_if(is_draft)             // or .cancel()
    .await?;
# Ok(()) }
```

## Stream to the user, broadcast to everyone else

```rust,no_run
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use turbo::{RequestExt, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
# #[laravel::input] #[validate(anyone)] pub struct StoreComment { #[validate(required)] body: String }
# mod posts { pub async fn show() {} }

pub async fn store(post: Post, input: ValidRequest<StoreComment>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let comment = create!(Comment { post_id: post.id, body: form.body }).await?;
    let stream = stream::append("comments", view("comments.partials.comment", data! { comment }));

    stream.clone().broadcast_to(&post).to_others().await?;

    if request.wants_turbo_stream() {
        return Ok(stream.into_response());
    }

    Ok(redirect!(posts::show, post.id).into_response())
}
```

`to_others` reads the `X-Socket-Id` header, which Echo adds to Turbo's requests when Turbo loads first: the entry file imports `@hotwired/turbo` before `./echo`. Broadcasts from queued jobs go to everyone.

## Refreshes

```rust,no_run
use turbo::stream;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# async fn example(post: Post) -> laravel::Result<()> {

stream::refresh().broadcast_to(&post).await?;                              // skips the page that made the change
stream::refresh().broadcast_to(&post).request_id(None::<String>).await?; // refreshes every page
# Ok(()) }
```

A `refresh` broadcast carries the request's `X-Turbo-Request-Id`, so the page that sent the request doesn't refresh itself. Pair refreshes with `turbo_refreshes_with(method="morph", scroll="preserve")`.
