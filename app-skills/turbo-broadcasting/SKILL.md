---
name: turbo-broadcasting
description: >-
  Broadcasts Turbo Streams over WebSockets (Reverb and Laravel Echo) in a Laravel Rust app. Activates when using
  broadcast_to, PendingBroadcast (to, to_others, now, cancel_if, morph, request_id), turbo::channel::public or presence;
  the #[turbo::broadcasts] attribute and its options (to, foreign_key, partial, target, action, refresh, public,
  presence, manual); the Broadcasting trait (broadcast_append, broadcast_replace, broadcast_remove, broadcast_refresh,
  broadcast_action); turbo_stream_from in templates; authorizing channels in src/routes/channels.rs; or when the user
  mentions real-time updates, live pages, broadcasting, WebSockets, Reverb or Echo.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Broadcasting Turbo Streams

Turbo Streams may also travel over WebSockets: a page subscribes to a channel with `{{ turbo_stream_from(post) }}`, and the app broadcasts streams to it, so every open page sees changes as they happen.

## Pick the approach

1. **A model's own changes** (a comment appears, updates, goes away): put `#[turbo::broadcasts(to = Post)]` **above** `#[model]`. Created appends the `comments.partials.comment` partial to `#comments`, updated replaces `#comment_7`, deleted removes it, on the post's channel. Nothing else to write.
2. **Pages that should just reload their data**: `#[turbo::broadcasts(to = Post, refresh)]`, or `stream::refresh().broadcast_to(&post)`, with `turbo_refreshes_with(method="morph", scroll="preserve")` in the layout.
3. **Anything else**: `stream::…(…).broadcast_to(channel).await?`, or the model's `Broadcasting` methods, such as `comment.broadcast_replace().await?`.

## Rules

- Every page that should update needs `{{ turbo_stream_from(model) }}`, and every private channel needs an authorization callback in `src/routes/channels.rs`: `channel.private("posts.{post}", …)`. A model's channel is `{table}.{route key}`.
- Broadcast children on the parent's channel (`to = Post`), so the page subscribes once.
- Broadcasts are queued and sent after the transaction commits. A pending broadcast does nothing until it's awaited.
- The user who made the change usually gets it over HTTP (a stream response or a redirect), so chain `.to_others()` on broadcasts sent from that request.
- `#[turbo::broadcasts]` already identifies the model for templates: don't add `#[turbo::record_identifier]` too.
- To broadcast only by hand, add `manual`. To skip a single change, use `.quietly()` on `create!`/`update!`, or `delete_quietly()`.
- Calling the `broadcast_*` methods needs `use turbo::Broadcasting;`.
- Queued listeners need a queue worker in production. Locally, `laravel dev` runs one.

## References

Find the installed references with `.agents/skills/turbo-basics/scripts/app-skills-path.sh`, then read, under that path:

| Reference | Covers |
| --- | --- |
| `turbo-broadcasting/references/broadcasting.md` | `broadcast_to`, channels, pending broadcasts, `to_others`, refreshes, authorization |
| `turbo-broadcasting/references/model-broadcasting.md` | `#[turbo::broadcasts]`, its options, the `Broadcasting` methods, `manual` |

Lines in their Rust snippets that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs.
