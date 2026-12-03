# Turbo for Laravel Rust — Specification

This crate brings [Turbo](https://turbo.hotwired.dev) to [Laravel Rust](https://laravel.com/rust) applications. It is a
rewrite of the PHP [`hotwired-laravel/turbo-laravel`](https://github.com/hotwired-laravel/turbo-laravel) package, keeping
the parts that are useful in a Laravel Rust app and reshaping them so the code reads like any other Rust code.

This document records every design decision. Each pull request implements one or more sections and links back here.

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Package shape](#2-package-shape)
3. [Turbo Streams](#3-turbo-streams)
4. [Request detection](#4-request-detection)
5. [Middleware](#5-middleware)
6. [Record identifiers (`dom_id` / `dom_class`)](#6-record-identifiers-dom_id--dom_class)
7. [Template helpers](#7-template-helpers)
8. [Broadcasting](#8-broadcasting)
9. [Model broadcasting (`#[turbo::broadcasts]`)](#9-model-broadcasting-turbobroadcasts)
10. [Hotwire Native](#10-hotwire-native)
11. [Testing helpers](#11-testing-helpers)
12. [Frontend setup](#12-frontend-setup)
13. [Delivery plan](#13-delivery-plan)
14. [Later](#14-later)

---

## 1. Goals and non-goals

**Goals**

- It's a Laravel Rust package, built by following the [package development guide](https://laravel.com/rust/docs/packages).
  It's tied to Laravel and isn't framework-agnostic.
- The API reads like idiomatic Rust: typed constructors, chained modifiers, extractors, extension traits and derives.
  There are no facades and no global helpers.
- Names stay close to the PHP package where that helps people move between the two, such as `.turbo()` and
  `assert_turbo_stream()`.

**Kept from the PHP package**

| Area | PHP | Here |
| --- | --- | --- |
| Stream responses | `turbo_stream()->append(...)` | `turbo::stream::append(...)` |
| Request detection | `$request->wantsTurboStream()` | `request.wants_turbo_stream()` |
| Middleware | `TurboMiddleware` | `turbo::Middleware` |
| Record identifiers | `dom_id($post)`, `dom_class($post)` | `post.dom_id()`, `{{ dom_id(post) }}` |
| Blade components | `<x-turbo::frame>`, `<x-turbo::stream-from>`, … | MiniJinja functions and a `frame` macro |
| Broadcasting | `$post->broadcastAppend()`, `TurboStream::broadcastAppend()` | `stream::append(...).broadcast_to(&post)` |
| Model broadcasting | `use Broadcasts;` | `#[turbo::broadcasts(..)]` |
| Hotwire Native | `recedeOrRedirectTo(...)` | `native.recede_or(redirect!(...))` |
| Testing | `InteractsWithTurbo`, `assertTurboStream()` | `turbo::testing::prelude::*` |

**Dropped (for now)**

- `Limiter` (debouncing broadcasts)
- Facades, global helpers, `Features`, `NamesResolver`
- `turbo::or(stream, redirect)`. Handlers use an explicit `if` instead. We may revisit this.

---

## 2. Package shape

### Crate

- The package is named `turbo-laravel` on crates.io, with `[lib] name = "turbo"`, so code writes `use turbo::…`.
- It's a workspace with `macros/` (`turbo-laravel-macros`, re-exported by `turbo`), the same layout as
  `inertia-laravel-rust`.
- It depends on `laravel-rust` with `default-features = false, features = ["database", "minijinja"]`: `database` for
  models and model events, `minijinja` for the template functions. `database` needs a driver to compile, which the
  application picks, so CI builds the package alone with `--features laravel-rust/database-sqlite`. `minijinja` is only enabled in `[dev-dependencies]`.
- There are no optional Cargo features in v1. `turbo::testing` is always compiled, just as `laravel::testing` is.

### Layout

```
src/
  lib.rs          crate docs, re-exports
  provider.rs     TurboServiceProvider
  config.rs       TurboConfig
  stream.rs       stream builders, Content, Streams, IntoResponse
  request.rs      RequestExt
  middleware.rs   turbo::Middleware
  record.rs       DomId, the record registry
  broadcast.rs    broadcast_to, channel::{public, presence}, IntoChannels
  native.rs       Native extractor, native routes
  views.rs        MiniJinja functions
  testing.rs      testing extension traits, prelude
macros/
  src/lib.rs      #[record_identifier], #[broadcasts]
resources/views/
  components.html the frame macro
resources/js/     the stream source element and echo.js, which turbo:install writes
docs/             the documentation, which turbo-laravel.com/rust/docs reads
app-skills/       the agent skills turbo:skills publishes, and their references
```

### Documentation

The documentation lives in `docs/`, one Markdown page per topic, in the PHP package's layout: each page starts with
front matter (`extends: _layouts.docs`, `title`, `description`, `order`), and the website reads the `docs/` folder
of both packages. The README is a front page that links to `https://turbo-laravel.com/rust/docs`.

Every page is compiled as doctests, through `#[cfg(doctest)]` modules in `src/lib.rs`, so a snippet that drifts from
the API fails `cargo test`:

- Snippets that need an app, a database or a request are `rust,no_run`; pure ones run and check their output.
- Lines starting with `# ` hold scaffolding (models, route stubs, `async fn` wrappers), which rustdoc and the website
  hide. The visible part reads like application code.
- Every other block names its language (`html`, `jinja`, `js`, `shell`), so rustdoc doesn't compile it.

The README isn't compiled, since GitHub and crates.io would show its hidden lines. Its example is also in
`docs/turbo-streams.md`, which is.

### Service provider

Applications install the package by registering its provider:

```rust
// src/app.rs
Application::configure()
    .with_providers(|providers| {
        providers.add(turbo::TurboServiceProvider);
    })
```

The provider does the following:

| Hook | Registers |
| --- | --- |
| `config` | `config.discover(env!("CARGO_CRATE_NAME"), env)` for `TurboConfig` |
| `register` → `middleware()` | `turbo::Middleware` prepended to the `web` group (see §5) |
| `register` → `views()` | the `turbo` view namespace (embedded `resources/views`, for the `frame` macro) and the MiniJinja functions |
| `register` → `routing()` | the Hotwire Native routes, when `native_routes` is on |
| `register` → `commands()` | `turbo:install` and `turbo:skills` (see §12), in the `local` and `testing` environments only |

An application removes the middleware with `web.remove::<turbo::Middleware>()`. It overrides package views at
`resources/views/vendor/turbo/…`.

### Configuration

```rust
#[derive(Debug, Clone, Section)]
pub struct TurboConfig {
    /// Register `/recede_historical_location`, `/resume_historical_location` and `/refresh_historical_location`.
    #[env("TURBO_NATIVE_ROUTES", default = true)]
    pub native_routes: bool,
    /// Send failed validation redirects from Turbo Frame requests to the matching form route (see §5).
    #[env("TURBO_FRAME_REDIRECTS", default = true)]
    pub frame_redirects: bool,
}
```

---

## 3. Turbo Streams

### Builders

Each action is a typed constructor that returns a `Stream`. Modifiers chain on the result.

```rust
use turbo::stream;

stream::append("comments", html)                  // <turbo-stream action="append" target="comments">
stream::prepend("comments", html)
stream::replace(&post, html)                      // target = post.dom_id() → "post_42"
stream::replace(&post, html).morph()              // method="morph"
stream::update("counter", count.to_string())
stream::update(&post, html).morph()
stream::before("comment_7", html)
stream::after("comment_7", html)
stream::remove(&comment)                          // no content
stream::refresh()                                 // <turbo-stream action="refresh">
stream::refresh().morph().preserve_scroll()       // method="morph" scroll="preserve"
```

**CSS selectors.** Every action except `refresh` has an `_all` variant that sets `targets` instead of `target`:

```rust
stream::remove_all(".notification")
stream::update_all(".unread-count", count.to_string())
stream::append_all(".feed", html)
```

**Custom actions.** `stream::action` is the escape hatch for Turbo custom actions:

```rust
stream::action("console_log").attr("message", "hi")
stream::action("highlight").target(&comment).content(html)
stream::action("highlight").targets(".comment").attr("color", "yellow")
```

**Extra attributes.** `.attr(name, value)` is available on every stream.

### Targets

The target argument is `impl Into<Target>`. It's implemented for `&str`, `String` and any `&M` where `M: DomId` (§6),
so a model can be passed directly and its `dom_id` becomes the target.

### Content

Content is `impl Into<turbo::Content>`, implemented for the following:

| Type | Rendered as |
| --- | --- |
| `laravel::view::View` | the rendered view; `view(...).fragment("form")` renders a single block |
| `laravel::view::Html` | raw HTML, unescaped |
| `String` / `&str` | text, HTML-escaped |

```rust
stream::append("comments", view("comments.partials.comment", data! { comment }))
stream::replace("post_form", view("posts.create", data! { errors }).fragment("form"))
stream::update("counter", count.to_string())
```

### Responses

`Stream` and `Streams` implement `IntoResponse` with `Content-Type: text/vnd.turbo-stream.html; charset=utf-8`.
`turbo::streams([...])` combines several streams into one response.

```rust
use turbo::{RequestExt, stream};

pub async fn store(request: Request, post: Post, Valid(form): Valid<StoreComment>) -> laravel::Result<Response> {
    let comment = create!(Comment { post: &post, body: form.body }).await?;

    if request.wants_turbo_stream() {
        return Ok(turbo::streams([
            stream::append("comments", view("comments.partials.comment", data! { comment })),
            stream::update(post.dom_id_with("comments_count"), post.comments_count.to_string()),
        ])
        .into_response());
    }

    Ok(redirect!(posts::show, &post).into_response())
}
```

The `<turbo-stream>` markup is built in Rust. The tag uses `laravel::view::Attributes`, which escapes values the way
templates do and rejects invalid attribute names. Text content goes through MiniJinja's `HtmlEscape` (laravel's own
`escape` is in an internal crate), so the package needs laravel's `minijinja` feature.

---

## 4. Request detection

An extension trait on `laravel::http::Request`:

```rust
use turbo::RequestExt;

request.wants_turbo_stream()          // Accept contains text/vnd.turbo-stream.html
request.turbo_frame()                 // Option<&str>, from the Turbo-Frame header
request.was_from_turbo_frame("comments")   // the Turbo-Frame header equals "comments"
request.turbo_request_id()            // Option<&str>, from X-Turbo-Request-Id
request.is_native()                   // see §10
```

---

## 5. Middleware

`turbo::Middleware` runs in the `web` group and has three jobs.

**a) 302 → 303.** When a Turbo request (one that accepts turbo streams) that isn't a GET gets a `302 Found`, the
middleware rewrites it to a `303 See Other`, so Turbo follows the redirect with a GET.

**b) Frame validation redirects.** When a Turbo Frame request fails validation, laravel-rust redirects back with errors
and old input flashed. But "back" is the Referer, which is the page around the frame, not the form. The middleware
rewrites the destination when all of these hold:

- the request has a `Turbo-Frame` header,
- the response is a redirect,
- the session has flashed validation errors,
- the current route's handler is a `store` or `update` action.

The form's URL follows laravel-rust's [resource](https://laravel.com/rust/docs/routing) convention, filled with the
current route's parameters:

| Current route | Redirects to |
| --- | --- |
| `…::store` on `/posts` | `/posts/create` |
| `…::update` on `/posts/{post}` | `/posts/{post}/edit` |

Packages have no public way to read laravel-rust's route table while handling a request, so the middleware can't check
that the form route exists. It relies on the convention instead. A resource without `create`/`edit` pages should turn
this off, or map its routes explicitly:

```rust
turbo::Middleware::new().without_frame_redirects()
turbo::Middleware::new().redirect_frame_failures(posts::publish, posts::review)   // uses laravel::url::route
```

`TurboConfig::frame_redirects = false` turns this off for the provider-registered middleware.

**Session timing.** laravel-rust moves flashed data into the session in `StartSession`, after the inner middleware have
returned. So the provider *prepends* `turbo::Middleware` to the `web` group, outside `StartSession`, and appends a small
private middleware that hands it the session. To replace it: `web.remove::<turbo::Middleware>().prepend(...)`.

**c) Request id.** The middleware stores `X-Turbo-Request-Id` in the request's context so `refresh` broadcasts sent
during the request carry it (§8). That stops the page that made the change from refreshing itself.

---

## 6. Record identifiers (`dom_id` / `dom_class`)

### In Rust

`DomId` has a blanket implementation for every `laravel::model::Model`, built from `M::META.morph` and the model's
key. No opt-in is needed on the Rust side.

```rust
use turbo::DomId;

comment.dom_id()                    // "comment_7"
comment.dom_id_with("edit")         // "edit_comment_7"
Comment::new_dom_id()               // "new_comment"
Comment::dom_class()                // "comment"
Comment::dom_class_with("card")     // "card_comment"
turbo::dom_id(&comment)             // same as comment.dom_id()
```

A model whose key isn't set yet (not persisted) produces `new_{morph}`, like PHP.

### In templates: `#[turbo::record_identifier]`

laravel-rust serializes a model into a template as a plain map, so a template can't tell which model it holds. Models
opt in with an attribute macro written **above** `#[model]`:

```rust
#[turbo::record_identifier]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    // …
}
```

It expands to roughly:

```rust
#[model]
#[serde(tag = "$model")]
pub struct Post { /* … */ }

laravel::__inventory::submit! {
    turbo::__Record::new::<Post>()   // "Post" → META.morph, META.table, META.route_key
}
```

- `#[model]` derives serde's `Serialize` and passes container `#[serde(...)]` attributes through, so the tag adds a
  `"$model": "Post"` entry. This works alongside the flattened relations and `rename_all`.
- The registry maps the struct name to the model's real `META`, so `#[model(table = …, morph = …, route_key = …)]`
  overrides are respected.
- `Target` takes `&str`, `String` and `&M` where `M: Model`. It can't also take `&String`, because that would overlap
  with the model impl (laravel could implement `Model` for `String`); write `name.as_str()`.
- `$model` isn't a valid Jinja identifier, so templates can't read it by accident. Loaded relations carry their own tag.
- Side effect: `"$model": "Post"` also shows up in JSON and Inertia output for models that opt in.
- Written below `#[model]`, it gives a compile error that says to write it above.

```html
<article id="{{ dom_id(post) }}" class="{{ dom_class(post) }}">      {# post_42 / post #}
  <turbo-frame id="{{ dom_id(post, 'comments') }}">                   {# comments_post_42 #}
    {% for comment in post.comments %}
      {% include "comments.partials.comment" %}
    {% endfor %}
  </turbo-frame>
</article>
```

```html
{# resources/views/comments/partials/comment.html #}
<div id="{{ dom_id(comment) }}" class="{{ dom_class(comment, 'card') }}">   {# comment_7 / card_comment #}
  {{ comment.body }}
</div>
```

**Plain maps.** Calling `dom_id(value)` on a map without `$model` is a template error that says how to fix it. The
two-string form works for anything:

```html
{{ dom_id("post", post) }}            {# post_42 — reads `id` from the map, or takes a plain key #}
{{ dom_id("post", none) }}            {# new_post #}
```

A later improvement, not a dependency, would be for laravel-rust to attach model metadata to template values itself,
removing the need for the attribute.

---

## 7. Template helpers

Functions render tags that don't wrap content. Every helper except `dom_id` and `dom_class` has a `turbo_` prefix, so
it can't clash with application functions.

```html
{{ dom_id(post) }}  {{ dom_id(post, "comments") }}  {{ dom_class(post) }}  {{ dom_class(post, "card") }}

{{ turbo_stream_from(post) }}                    {# <turbo-echo-stream-source channel="posts.42" type="private"> #}
{{ turbo_stream_from(post, type="public") }}
{{ turbo_stream_from("dashboard") }}

{{ turbo_refreshes_with(method="morph", scroll="preserve") }}   {# turbo-refresh-method + turbo-refresh-scroll meta #}
{{ turbo_exempts_page_from_cache() }}            {# <meta name="turbo-cache-control" content="no-cache"> #}
{{ turbo_exempts_page_from_preview() }}          {# <meta name="turbo-cache-control" content="no-preview"> #}
{{ turbo_page_requires_reload() }}               {# <meta name="turbo-visit-control" content="reload"> #}
{{ turbo_page_view_transition() }}               {# <meta name="view-transition" content="same-origin"> #}

{% if is_native() %}…{% endif %}
```

The `frame` macro wraps content:

```html
{% from "turbo::components" import frame %}

{% call frame(post, "comments", attrs={"src": route("comments::index", post), "loading": "lazy"}) %}
  Loading…
{% endcall %}
{# <turbo-frame id="comments_post_42" src="…" loading="lazy">Loading…</turbo-frame> #}

{{ frame("modal") }}                    {# no call block needed for an empty frame #}
```

The first argument is a model (identified as in §6) or a string id. The optional second argument is a `dom_id`
prefix. `attrs` follows laravel-rust's component attribute conventions (`attributes(attrs)`).

---

## 8. Broadcasting

Broadcasting uses `laravel::broadcast` (Reverb, queued delivery, held until the transaction commits, `to_others`).
Every stream builder gets a `.broadcast_to(...)` terminal that returns a pending broadcast to `.await`.

```rust
use turbo::{channel, stream};

stream::append("comments", view("comments.partials.comment", data! { comment }))
    .broadcast_to(&post)                         // private-posts.42
    .to_others()                                 // skips the X-Socket-Id sender
    .await?;

stream::remove(&comment).broadcast_to(channel::public(&post)).await?;    // posts.42
stream::refresh().broadcast_to(channel::presence(&post)).await?;         // presence-posts.42
stream::replace(&post, html).broadcast_to("dashboard").await?;           // private-dashboard
stream::update("stats", html).broadcast_to([&post, &other]).await?;      // several channels
```

### Channel names

`broadcast_to` takes `impl IntoChannels`:

| Argument | Channel |
| --- | --- |
| `&M` where `M: Model` | private `{META.table}.{route_key}`, e.g. `private-posts.42` |
| `channel::public(&post)` / `channel::presence(&post)` | the same name, with that visibility |
| `&str` / `String` | private, the name as given |
| `channel::public("lobby")` | public, the name as given |
| `channel::private(x)` | private (the default, for symmetry) |
| arrays / `Vec` of the above | every channel |

The convention matches laravel-rust's broadcasting guide, so channel authorization binds the model:

```rust
// src/routes/channels.rs
channel.private("posts.{post}", async |user: Authenticated<User>, post: Post| post.team_id == user.team_id);
```

### Configuring a pending broadcast

`PendingBroadcast` chains the same configuration as PHP's:

| PHP | Rust |
| --- | --- |
| `->to($channel)`, `toPrivateChannel`, `toPresenceChannel` | `.to(channels)`, with `channel::private`/`presence`/`public` |
| `->action()`, `->target()`, `->targets()` | `.action(name)`, `.target(t)`, `.targets(selector)` |
| `->partial()`, `->view()`, `->content()` | `.content(view(..))`, `.content(html)`, `.content(text)` |
| `->attributes([...])` | `.attr(name, value)`, once per attribute |
| `->morph()`, `->method('morph')` | `.morph()` (and `.preserve_scroll()`) |
| `->toOthers()` | `.to_others()` |
| `->later()` | the default (queued); `.now()` publishes right away |
| `->cancel()`, `->cancelIf($condition)` | `.cancel()`, `.cancel_if(bool)` |

`lazyCancelIf` isn't needed: the broadcast is awaited where it's built, so `cancel_if` sees the current state. `fake()`
is laravel's `broadcast::fake()`.

### Rendering and the payload

The stream is rendered when the broadcast is awaited, in the awaiting process, and sent through
`laravel::broadcast::{public, private, presence}(name).send(…)`, once per channel. It's queued and held until the
transaction commits, or published right away with `.now()`.

The event name is `turbo.stream` and the payload is `{"message": "<turbo-stream …>"}`. That follows laravel-rust's
convention for one-off broadcasts (a dotted name such as `export.progress`, with no event struct and no listeners),
rather than the PHP package's `HotwiredLaravel\TurboLaravel\Events\TurboStreamBroadcast`. Echo listens for it as
`.turbo.stream`, so the JS element (§12) is this package's own, not the PHP stub.

### Refresh deduplication

A `refresh` stream broadcast during a request picks up the request's `X-Turbo-Request-Id` from the context stored by
the middleware (§5c), and renders it as `request-id="…"`. `.request_id(None)` opts out, and `.request_id(Some(id))`
sets it explicitly. Queued listeners (§9) carry the id with the job.

---

## 9. Model broadcasting (`#[turbo::broadcasts]`)

Models broadcast their own changes by hooking into laravel-rust [model events](https://laravel.com/rust/docs/models#events)
(`Created<M>`, `Updated<M>`, `Deleted<M>`). There are no observers.

```rust
#[turbo::broadcasts(to = Post)]        // the `post_id` column → posts.{post_id}; omit `to` for the model's own channel
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
    // …
}
```

`#[turbo::broadcasts]` is an attribute macro, like `#[turbo::record_identifier]`: one attribute instead of a derive
plus a helper attribute. It adds the listeners next to the struct, and it also identifies the model the way
`#[turbo::record_identifier]` does (the serde tag and the template registry), since the partials use
`dom_id(comment)`. So a broadcasting model needs only this attribute. `#[turbo::record_identifier]` stays for models
that don't broadcast but appear in `dom_id`/`dom_class`/`turbo_stream_from`. Writing both is allowed, in either
order, and identifies the model once. It goes above `#[model]`, with a compile error that says so otherwise.

### Defaults

| Event | Stream | Target | Content | Listener |
| --- | --- | --- | --- | --- |
| `Created<Comment>` | `append` | `comments` (the table) | `view("comments.partials.comment", data! { comment })` | queued |
| `Updated<Comment>` | `replace` | `comment_7` (`dom_id`) | same partial | queued |
| `Deleted<Comment>` | `remove` | `comment_7` (`dom_id`) | — | after commit, not queued |

- The partial follows laravel-rust's [templates](https://laravel.com/rust/docs/templates) convention:
  `{table}.partials.{morph}`. The model is passed under its morph name.
- Queued listeners reload the model by key, so the broadcast renders the latest row. `Deleted` can't be queued
  because the row is gone, so it runs right after the commit.
- The attribute writes real `#[laravel::event::listener]` functions in the model's crate (queued ones for `Created` and
  `Updated`, a plain one for `Deleted`), so laravel discovers them like the app's own listeners, and queued jobs are
  named and registered the same way. Applications discover their `app` crate automatically. A model in another
  crate needs `events.discover("that_crate")`.
- `to = Post` names the parent type, so the channel is `{Post::META.table}.{post_id}`, checked at compile time.
  `foreign_key = "author_id"` names another column. The parent's channel uses its key, not a custom route key.

### Overrides

```rust
#[turbo::broadcasts(
    to = Post,                       // or omit for the model's own channel
    foreign_key = "author_id",       // with `to`: the column that holds the parent's key (default `post_id`)
    partial = "comments.partials.card",
    target = "post_comments",
    action = prepend,                // the Created action: append (default) | prepend
    refresh,                         // send a single `refresh` stream on every event instead of streams
    public,                          // or `presence`; default private
    manual,                          // no model-event listeners; the options apply to `Broadcasting` only
)]
```

`manual` (a bare flag like `refresh` and `public`, rather than `auto = false`) turns off the automatic broadcasts and
keeps the options for broadcasting by hand. `action` and `refresh` only change the automatic broadcasts, so combining
them with `manual` is a compile error.

### Broadcasting by hand

PHP's `$comment->broadcastAppend()` family is the `turbo::Broadcasting` trait, which `#[turbo::broadcasts]`
implements. `#[turbo::record_identifier]` only identifies models for `dom_id`/`dom_class`; a model that should
broadcast only by hand uses `#[turbo::broadcasts(manual)]`.

```rust
use turbo::Broadcasting;

comment.broadcast_append().await?;                    // also broadcast_prepend
comment.broadcast_before("comment_3").await?;         // also broadcast_after
comment.broadcast_replace().morph().await?;           // also broadcast_update
comment.broadcast_remove().to_others().await?;
comment.broadcast_refresh().await?;
comment.broadcast_action("highlight").attr("color", "yellow").await?;
comment.broadcast_append().to(&other_post).await?;    // PHP's broadcastAppendTo(..)
```

- Each method returns a `PendingBroadcast` (§8), so the PHP chain (`to`, `target`, `content`, `attr`, `morph`,
  `to_others`, `now`, `cancel_if`, …) applies.
- Defaults come from the model's `#[turbo::broadcasts]` options (`to`, `partial`, `target`, visibility): by default
  the model's own private channel, `{table}.partials.{morph}`, and the table as the target of new models.
- `broadcast_action` targets the table for `append`/`prepend` and the model's `dom_id` otherwise, like PHP's
  `broadcastActionTo`, with no content until `.content(..)`.
- The automatic broadcasts are built on these methods, so both paths render the same streams.

### Muting

laravel-rust's existing tools turn auto-broadcasting off: `.quietly()` on `create!`/`update!`, `delete_quietly()`, and
`model::without_events(async { … })`.

---

## 10. Hotwire Native

### Extractor

```rust
use turbo::Native;

pub async fn store(native: Native, Valid(form): Valid<StorePost>) -> laravel::Result<Redirect> {
    let post = create!(Post { title: form.title }).await?;

    Ok(native.recede_or(redirect!(posts::show, &post)).with("status", "Post created."))
}
```

- `native.recede_or(redirect)`, `native.resume_or(redirect)`, `native.refresh_or(redirect)`. On a native request
  they return a `Redirect` to the matching historical-location route, keeping the given redirect's query string (as
  PHP does). Otherwise they return the given redirect unchanged. Both branches have the same type. Chain `.with(..)`
  after `recede_or(..)` to flash data either way.
- `native.is_native()` checks for a User-Agent containing `Hotwire Native`, or the legacy `Turbo Native`.
- `request.is_native()` (via `RequestExt`) gives the same answer without the extractor.
- In templates, `is_native()` reads a per-request view value that `turbo::Middleware` shares.

### Routes

When `TurboConfig::native_routes` is on, the provider registers:

| Route | Response |
| --- | --- |
| `GET /recede_historical_location` | `Recede…` placeholder page |
| `GET /resume_historical_location` | `Resume…` placeholder page |
| `GET /refresh_historical_location` | `Refresh…` placeholder page |

The paths are the same as in PHP, so existing native apps work unchanged.

---

## 11. Testing helpers

These are extension traits on laravel-rust's test request, test response and `BroadcastFake`, imported through a
prelude:

```rust
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;

#[laravel::test]
async fn posting_a_comment_streams_it(app: Application) {
    app.post("/posts/1/comments")
        .turbo()                                   // PHP: $this->turbo()
        .form([("body", "Hi")])
        .await
        .assert_turbo_stream()                     // PHP: assertTurboStream()
        .count(2)
        .has(|s| s.action("append").target("comments").see("Hi"))
        .has(|s| s.action("update").target("comments_count"));

    app.get("/posts/1").from_turbo_frame("comments").await.assert_ok();   // PHP: fromTurboFrame()
    app.get("/posts/1").await.assert_not_turbo_stream();
}

#[laravel::test]
async fn native_store_recedes(app: Application) {
    app.post("/posts")
        .native()                                  // PHP: hotwireNative()
        .form([("title", "Hi")])
        .await
        .assert_redirect_recede()                  // also assert_redirect_resume / assert_redirect_refresh
        .assert_session_has("status", "Post created.");
}

#[laravel::test]
async fn creating_a_comment_broadcasts(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    create!(Comment { post_id: 1, body: "Hi" }).await?;

    broadcasts.assert_turbo_stream_broadcasted(|s| {
        s.channel("private-posts.1").action("append").target("comments")
    });

    Ok(())
}
```

| Extension | Methods |
| --- | --- |
| Test request | `.turbo()`, `.from_turbo_frame(id)`, `.native()` |
| Test response | `.assert_turbo_stream()` → matcher, `.assert_not_turbo_stream()`, `.assert_redirect_recede()`, `.assert_redirect_resume()`, `.assert_redirect_refresh()` |
| Stream matcher | `.count(n)`, `.has(\|s\| …)`, `.missing(\|s\| …)` |
| Single stream | `.action(a)`, `.target(t)`, `.targets(t)`, `.attr(k, v)`, `.see(text)`, `.channel(c)` (broadcasts only) |
| `BroadcastFake` | `.assert_turbo_stream_broadcasted(\|s\| …)`, `.assert_turbo_stream_broadcasted_times(n, \|s\| …)`, `.assert_no_turbo_stream_broadcasted()` |

`StreamAssertions` methods take and return `self`, so a chain reads top to bottom. A failed assertion lists every
stream it found. `.native()` sends a `Hotwire Native` User-Agent.

---

## 12. Frontend setup: `turbo:install`

`laravel turbo:install` sets up an application's frontend. laravel-rust has no `vendor:publish`, so the command writes
the files itself, from copies embedded with `include_str!`. The provider registers it only in the `local` and `testing`
environments, since it changes the application's files.

In order, it:

1. Finds the entry file, `resources/js/app.{ts,tsx,js,jsx}`. Without one it fails before writing anything, and prints
   the imports to add by hand.
2. Writes `resources/js/elements/turbo-echo-stream-source.js`, the element `turbo_stream_from` renders. It's adapted
   from the PHP package's element and listens for `.turbo.stream` (§8). It's plain JavaScript, which TypeScript
   applications import without types. An existing file is kept unless `--force` is passed.
3. Unless `--without-broadcasting`:
   - writes `resources/js/echo.js`, Laravel's usual Echo setup for Reverb, which sets `window.Echo`. When the
     application already configures Echo (an `echo.js` exists, or the entry file calls `new Echo(` or
     `configureEcho(`), it writes nothing and warns that the element needs `window.Echo`, even with `--force`: two
     Echo instances would open two connections;
   - adds the missing `VITE_REVERB_*="${REVERB_*}"` lines to `.env` and `.env.example`.
4. Adds the missing imports (`@hotwired/turbo`, `./echo`, `./elements/turbo-echo-stream-source`) after the entry
   file's last import. It never rewrites the rest of the file, so running it again changes nothing.
5. Adds `<meta name="csrf-token" content="{{ csrf_token() }}">` before `</head>` in `resources/views/app.html`.
   Turbo sends it as `X-CSRF-Token`, which `PreventRequestForgery` accepts.
6. Unless `--no-install`, installs `@hotwired/turbo` (and `laravel-echo` and `pusher-js` for broadcasting) with the
   package manager the lockfile names: pnpm, yarn, bun, or npm otherwise. It doesn't build, since `npm run dev` runs
   Vite.

Unlike the PHP command, it doesn't support importmaps (laravel-rust has none), doesn't add a `libs/` folder and doesn't
overwrite the entry file. `docs/installation.md` keeps the manual steps for applications that set things up by hand.

### Agent skills: `turbo:skills`

laravel-rust applications ship with `AGENTS.md` and [Agent Skills](https://agentskills.io) in `.agents/skills/`, whose
`writing-laravel-rust-apps` skill reads version-matched docs from the installed `laravel-rust` crate. laravel-rust has
no way for packages to add skills, so turbo-laravel follows the same pattern itself:

- `app-skills/` holds six skills: `turbo-basics`, `turbo-drive`, `turbo-frames`, `turbo-streams`,
  `turbo-broadcasting` and `turbo-testing`. Each `SKILL.md` is thin: when to use it, rules, pitfalls and the list of its
  references.
- The references (`app-skills/*/references/*.md`) are concise recipes for agents. They stay in the installed crate, and
  `turbo-basics/scripts/app-skills-path.sh` (laravel-rust's `docs-path.sh`, adapted) prints where, so `cargo update`
  updates what agents read. They're compiled as doctests, like `docs/`.
- `laravel turbo:skills` writes the `SKILL.md` files (and the script) to `.agents/skills/turbo-*/`, from copies embedded
  with `include_str!`. It rewrites them every run, reporting each as written, updated or skipped when unchanged: the
  package owns them, which every `SKILL.md` says in a "Managed by turbo-laravel" comment.
- It removes `turbo-*` skill folders this version no longer ships, but only ones with that comment, so the
  application's own skills stay.
- It writes `app-skills/guideline.md`, which says which skill to activate when, between `<!-- turbo-laravel -->` and
  `<!-- /turbo-laravel -->` in `AGENTS.md`, replacing the block on later runs. Without an `AGENTS.md`, it warns.
- `turbo:install` runs it, unless `--without-skills`.

---

## 13. Delivery plan

Every PR ships its own tests and links to its section here. PRs are stacked in this order:

| # | PR | Sections | Depends on |
| --- | --- | --- | --- |
| 0 | Scaffold and spec (committed to `0.x`) | §1, §2 (provider stub, config, CI) | — |
| 1 | Streams | §3 | 0 |
| 2 | Request detection and middleware | §4, §5 | 1 |
| 3 | Record identifiers | §6 | 0 |
| 4 | Template helpers | §7 | 3 |
| 5 | Broadcasting | §8 | 1, 2, 3 |
| 6 | Model broadcasting | §9 | 5 |
| 7 | Hotwire Native | §10 | 2 |
| 8 | Testing helpers | §11 | 1, 5, 7 |
| 9 | README and docs | guides | all |
| 10 | Install command | §12 | 9 |
| 11 | Documentation | §2 | 10 |
| 12 | Agent skills | §12 | 11 |

---

## 14. Later

- `Limiter`-style debouncing for broadcasts. laravel's queued listeners already support `debounce_for`, which
  `#[turbo::broadcasts(debounce = …)]` could pass through.
- `turbo::or(stream, redirect)`, if the explicit `if` gets repetitive.
- laravel-rust attaching model metadata to template values, which would make `#[turbo::record_identifier]`
  unnecessary.
