---
name: turbo-basics
description: >-
  Basics of building a Laravel Rust app with Turbo through the turbo-laravel crate (`use turbo::…`). Activates when
  starting a feature in an app that uses Turbo; rendering pages with MiniJinja templates; using dom_id, dom_class,
  DomId, #[turbo::record_identifier], turbo_stream_from, turbo_refreshes_with, is_native or the `frame` macro from
  "turbo::components"; checking RequestExt (wants_turbo_stream, turbo_frame, was_from_turbo_frame, is_native); using
  the Native extractor (recede_or, resume_or, refresh_or); or when the user mentions Hotwire, Turbo, HTML over the
  wire, Hotwire Native or partial page updates.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Turbo Basics

This app sends **HTML over the wire**: handlers render [MiniJinja templates](https://laravel.com/rust/docs/views) under `resources/views`, and Turbo makes those pages feel like a single-page app. There's no client-side router and no JSON API for pages.

Hotwire has four parts. Pick the simplest one that does the job:

1. **Turbo Drive** turns link clicks and form submissions into `fetch` requests and swaps the `<body>`. It's on for every page. Activate `turbo-drive` for morphing, caching and navigation attributes.
2. **Turbo Frames** scope navigation to a part of the page, such as inline editing or a lazy-loaded section. Activate `turbo-frames`.
3. **Turbo Streams** change several parts of the page after a form submission. Activate `turbo-streams`.
4. **Broadcasting** sends Turbo Streams over WebSockets, to every page watching a model. Activate `turbo-broadcasting`.

**Stimulus** is the usual companion for small JavaScript behaviors. turbo-laravel doesn't wrap it; the `stimulus-laravel` crate installs it (`laravel stimulus:install`) and makes controllers (`laravel stimulus:make <name>`).

Activate `turbo-testing` when writing tests for any of these.

## Rules

- Write handlers as usual: render a view, or redirect after a form submission. Turbo Drive follows redirects, so a plain resource handler already works with Turbo. Reach for frames and streams only when they improve the experience.
- Keep a redirect next to every Turbo Stream response, for requests that don't come from Turbo.
- A handler can't take both `Request` and `Valid<T>`, since both read the body. Take `ValidRequest<T>` and call `into_parts()` when it needs the request too.
- Give the element that renders a model `id="{{ dom_id(model) }}"`, so streams and frames can find it. Templates only know a value is a model when it has `#[turbo::record_identifier]` (or `#[turbo::broadcasts]`), written **above** `#[model]`.
- Follow the resource conventions: forms render in `create` and `edit` handlers and submit to `store` and `update`. The middleware relies on these names for failed validations inside frames.
- Put a model's partial at `resources/views/{table}/partials/{morph}.html`, as in `comments/partials/comment.html`. Pages and streams share it.
- The middleware that turns redirects into `303`s after Turbo form submissions is registered by `turbo::TurboServiceProvider`. Don't add it again.

## References

The detailed references ship with the installed crate, so they match its version. Find them with:

```sh
.agents/skills/turbo-basics/scripts/app-skills-path.sh
```

Then read, under that path:

| Reference | Covers |
| --- | --- |
| `turbo-basics/references/requests.md` | `RequestExt`, the middleware, handlers that serve Turbo and browsers |
| `turbo-basics/references/templates.md` | `dom_id`, `dom_class`, `#[turbo::record_identifier]`, the template functions and the `frame` macro |
| `turbo-basics/references/hotwire-native.md` | `Native`, `is_native()`, the historical location routes |

In the references' Rust snippets, lines that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs.
