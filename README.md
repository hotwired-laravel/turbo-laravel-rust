# Turbo for Laravel Rust

[Turbo](https://turbo.hotwired.dev) for [Laravel Rust](https://laravel.com/rust) applications: Turbo Streams, Turbo
Frames, broadcasting over Reverb, model broadcasting and Hotwire Native, with an API that reads like the rest of your
Rust code.

```rust
use turbo::{RequestExt, stream};

pub async fn store(request: Request, post: Post, Valid(form): Valid<StoreComment>) -> laravel::Result<Response> {
    let comment = create!(Comment { post_id: post.id, body: form.body }).await?;

    if request.wants_turbo_stream() {
        return Ok(stream::append("comments", view("comments.partials.comment", data! { comment })).into_response());
    }

    Ok(Redirect::route(posts::show, &post).into_response())
}
```

The design, and the reasoning behind each decision, lives in [`SPEC.md`](SPEC.md).

- [Installation](#installation)
- [Frontend setup](#frontend-setup)
- [Turbo Streams](#turbo-streams)
- [Request detection](#request-detection)
- [The middleware](#the-middleware)
- [Record identifiers](#record-identifiers)
- [Template helpers](#template-helpers)
- [Broadcasting](#broadcasting)
- [Model broadcasting](#model-broadcasting)
- [Hotwire Native](#hotwire-native)
- [Testing](#testing)
- [Configuration](#configuration)

## Installation

```shell
cargo add turbo-laravel-rust --git https://github.com/hotwired-laravel/turbo-laravel-rust
```

Register the service provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(turbo::TurboServiceProvider);
    })
```

The provider adds `turbo::Middleware` to the `web` group, the template functions, the `turbo::components` view,
the Hotwire Native routes and the `turbo:install` command.

## Frontend setup

Run the install command:

```shell
laravel turbo:install
```

It installs `@hotwired/turbo`, `laravel-echo` and `pusher-js` with your package manager, writes the
`turbo-echo-stream-source` element and an `echo.js` configured for Reverb to `resources/js`, imports them from your
entry file, adds the `VITE_REVERB_*` variables to `.env`, and adds a `csrf-token` meta tag to
`resources/views/app.html`. Running it again changes nothing.

| Flag | Effect |
| --- | --- |
| `--without-broadcasting` | Leave out Echo, for applications that don't broadcast streams. |
| `--force` | Replace the element if it exists. |
| `--no-install` | Don't install the npm packages. |

If your application already configures Echo, the command leaves that setup alone. The element needs `window.Echo`, so
make sure your setup sets it. The command is only available in the `local` and `testing` environments.

### By hand

Install Turbo, and Laravel Echo for broadcasts:

```shell
npm install @hotwired/turbo laravel-echo pusher-js
```

Copy [`resources/js/turbo-echo-stream-source.js`](resources/js/turbo-echo-stream-source.js) from this repository to
`resources/js/elements/turbo-echo-stream-source.js` in your application. It's the custom element that
`turbo_stream_from` renders, and it connects Echo channels to Turbo by listening for the `turbo.stream` broadcasts
this package sends. Then import Turbo and the element in your JavaScript entry point, after you configure Echo for
Reverb so that it sets `window.Echo` (see [`resources/js/echo.js`](resources/js/echo.js)):

```js
// resources/js/app.js
import '@hotwired/turbo'
import './echo'
import './elements/turbo-echo-stream-source'
```

Turbo sends the CSRF token from a `csrf-token` meta tag with its form submissions, so render one in your layout:

```html
<meta name="csrf-token" content="{{ csrf_token() }}">
```

## Turbo Streams

Each action has a constructor that returns a stream. Modifiers chain on the result, and a stream is a response:

```rust
use turbo::stream;

stream::append("comments", view("comments.partials.comment", data! { comment }))
stream::prepend("comments", html)
stream::replace(&post, html)                     // target = post.dom_id() → "post_42"
stream::replace(&post, html).morph()             // method="morph"
stream::update("counter", count.to_string())     // text is escaped
stream::before("comment_7", html)
stream::after("comment_7", html)
stream::remove(&comment)
stream::refresh().morph().preserve_scroll()
```

Every action except `refresh` has an `_all` variant that takes a CSS selector:

```rust
stream::remove_all(".notification")
stream::update_all(".unread-count", count.to_string())
```

Content is a `View` (`view(..).fragment("form")` renders one block), `Html` (sent as it is) or a string (escaped).
`stream::action("name")` builds a custom action, with `.target()`, `.targets()`, `.content()` and `.attr()`.
`turbo::streams([...])` sends several streams in one response.

## Request detection

```rust
use turbo::RequestExt;

request.wants_turbo_stream()             // Accept lists text/vnd.turbo-stream.html
request.turbo_frame()                    // Option<&str>, from Turbo-Frame
request.was_from_turbo_frame("comments")
request.turbo_request_id()               // Option<&str>, from X-Turbo-Request-Id
request.is_native()                      // a Hotwire Native app
```

## The middleware

`turbo::Middleware`, which the provider adds to the `web` group:

- turns a `302` after a Turbo form submission into a `303`, so Turbo follows it with a `GET`;
- sends a failed validation inside a Turbo Frame to the form's page instead of back to the page around the frame:
  from `…::store` on `/posts` to `/posts/create`, and from `…::update` on `/posts/{post}` to `/posts/{post}/edit`;
- keeps the request's `X-Turbo-Request-Id` for `refresh` broadcasts, and tells templates about Hotwire Native apps.

The frame redirects follow the [resource](https://laravel.com/rust/docs/routing) convention. Map other routes, or
turn them off, by replacing the middleware in `src/app.rs`:

```rust
.with_middleware(|middleware, _| {
    middleware.web(|web| {
        web.remove::<turbo::Middleware>()
            .prepend(turbo::Middleware::new().redirect_frame_failures(posts::publish, posts::review));
    });
})
```

`TURBO_FRAME_REDIRECTS=false` turns the frame redirects off without replacing the middleware.

## Record identifiers

Every model has a `dom_id` and a `dom_class`:

```rust
use turbo::DomId;

comment.dom_id()                 // "comment_7"
comment.dom_id_with("edit")      // "edit_comment_7"
Comment::new_dom_id()            // "new_comment"
Comment::dom_class()             // "comment"
Comment::dom_class_with("card")  // "card_comment"
```

To use them in templates, write `#[turbo::record_identifier]` above `#[model]` (models with
[`#[turbo::broadcasts]`](#model-broadcasting) already have it):

```rust
#[turbo::record_identifier]
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}
```

```html
<div id="{{ dom_id(comment) }}" class="{{ dom_class(comment, 'card') }}">{{ comment.body }}</div>
<turbo-frame id="{{ dom_id(post, 'comments') }}">…</turbo-frame>
{{ dom_id("post", value) }}   {# for values that aren't marked models #}
```

The attribute adds `#[serde(tag = "$model")]` to the model, so its serialized form names its type. The tag also
appears in the model's JSON and Inertia output.

## Template helpers

```html
{{ turbo_stream_from(post) }}                   {# subscribes to private-posts.42 #}
{{ turbo_stream_from(post, type="public") }}
{{ turbo_stream_from("dashboard") }}
{{ turbo_refreshes_with(method="morph", scroll="preserve") }}
{{ turbo_exempts_page_from_cache() }}
{{ turbo_exempts_page_from_preview() }}
{{ turbo_page_requires_reload() }}
{{ turbo_page_view_transition() }}
{% if is_native() %}…{% endif %}

{% from "turbo::components" import frame %}
{% call frame(post, "comments", attrs={"src": route("comments::index", post), "loading": "lazy"}) %}
  Loading…
{% endcall %}
```

## Broadcasting

Every stream can be broadcast to the pages subscribed with `turbo_stream_from`:

```rust
use turbo::{channel, stream};

stream::append("comments", view("comments.partials.comment", data! { comment }))
    .broadcast_to(&post)             // private-posts.42
    .to_others()
    .await?;

stream::remove(&comment).broadcast_to(channel::public(&post)).await?;
stream::refresh().broadcast_to(channel::presence(&post)).await?;
stream::update("stats", html).broadcast_to("dashboard").await?;
```

A pending broadcast is configured by chaining before it's awaited: `.to(channels)`, `.action(..)`, `.target(..)`,
`.targets(..)`, `.content(..)`, `.attr(..)`, `.morph()`, `.preserve_scroll()`, `.to_others()`, `.now()`, `.cancel()`
and `.cancel_if(..)`.

A model's channel is `{table}.{route key}`, so authorize it in `src/routes/channels.rs` with model binding:

```rust
channel.private("posts.{post}", async |user: Authenticated<User>, post: Post| post.team_id == user.team_id);
```

Broadcasts are queued and wait for the database transaction to commit; `.now()` publishes right away. A `refresh`
broadcast carries the current request's `X-Turbo-Request-Id`, so the page that made the change doesn't refresh
itself.

## Model broadcasting

```rust
#[turbo::broadcasts(to = Post)]   // the post's channel, from `post_id`
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}
```

| Event | Stream | Listener |
| --- | --- | --- |
| Created | `append` `comments.partials.comment` into `comments` | queued |
| Updated | `replace` `comment_7` with the partial | queued |
| Deleted | `remove` `comment_7` | after the commit |

`#[turbo::broadcasts]` also identifies the model, as `#[turbo::record_identifier]` does, so it's the only attribute a
broadcasting model needs. The partial gets the model as `comment`. Options: `to = Parent` (with `foreign_key = "…"`), `partial = "…"`,
`target = "…"`, `action = prepend`, `refresh` (a `refresh` stream on every change) and `public` or `presence`.
`manual` turns the automatic broadcasts off while keeping the other options for broadcasting by hand. Silence a single
change with laravel's `.quietly()`, `delete_quietly()` or `model::without_events`.

### Broadcasting by hand

Models with `#[turbo::broadcasts]` broadcast their own streams, with its options; add `manual` to broadcast only by
hand. Each method returns the same pending broadcast as `broadcast_to`, so it chains the same way:

```rust
use turbo::Broadcasting;

comment.broadcast_append().to_others().await?;
comment.broadcast_before("comment_3").await?;
comment.broadcast_replace().morph().await?;
comment.broadcast_remove().await?;
comment.broadcast_refresh().await?;
comment.broadcast_action("highlight").attr("color", "yellow").await?;
comment.broadcast_append().to(&other_post).cancel_if(comment.is_draft).await?;
```

## Hotwire Native

```rust
use turbo::Native;

pub async fn store(native: Native, Valid(form): Valid<StorePost>) -> laravel::Result<Redirect> {
    let post = create!(Post { title: form.title }).await?;

    Ok(native.recede_or(Redirect::route(posts::show, &post)).with("status", "Post created."))
}
```

`recede_or`, `resume_or` and `refresh_or` send browsers to the given redirect, and native apps to
`/recede_historical_location`, `/resume_historical_location` or `/refresh_historical_location`, which the provider
registers.

## Testing

```rust
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;

#[laravel::test]
async fn posting_a_comment_streams_it(app: Application) {
    app.post("/posts/1/comments")
        .turbo()
        .form([("body", "Hi")])
        .await
        .assert_turbo_stream()
        .count(1)
        .has(|s| s.action("append").target("comments").see("Hi"));

    app.get("/posts/1").from_turbo_frame("comments").await.assert_ok();
    app.post("/posts").native().form([("title", "Hi")]).await.assert_redirect_recede();
}

#[laravel::test]
async fn creating_a_comment_broadcasts(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();
    create!(Comment { post_id: 1, body: "Hi" }).await?;

    broadcasts.assert_turbo_stream_broadcasted(|s| s.channel("private-posts.1").action("append"));
    Ok(())
}
```

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `TURBO_NATIVE_ROUTES` | `true` | Register the Hotwire Native historical location routes. |
| `TURBO_FRAME_REDIRECTS` | `true` | Send failed validations in a Turbo Frame to the form's page. |

Change them in `src/app.rs` with `config.section_mut::<turbo::TurboConfig>()`.

## License

Turbo for Laravel Rust is open-sourced software licensed under the [MIT license](LICENSE.md).
