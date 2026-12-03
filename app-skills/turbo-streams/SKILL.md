---
name: turbo-streams
description: >-
  Develops with Turbo Streams in HTTP responses in a Laravel Rust app. Activates when using `turbo::stream` (append,
  prepend, replace, update, remove, before, after, refresh, action and their `_all` variants), `turbo::streams`,
  `Streams`, `Stream`, morph or preserve_scroll; returning streams from handlers when request.wants_turbo_stream();
  rendering partials or view fragments as stream content; writing custom stream actions; or when the user mentions
  Turbo Streams, partial page updates, or changing several parts of a page after a form submission.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Turbo Streams

A Turbo Stream tells Turbo to change one part of the page: `<turbo-stream action="append" target="comments">` with the new HTML in a `<template>`. A handler may answer a Turbo form submission with streams instead of a redirect, to change several parts of the page without reloading it.

In Rust, it's `stream::append("comments", view("comments.partials.comment", data! { comment }))`.

## Rules

- Return streams only when `request.wants_turbo_stream()`, and redirect otherwise. Streams improve a page that already works without them.
- Validated handlers take `ValidRequest<T>`, not `Request` and `Valid<T>`, which both read the body. `let (form, request) = input.into_parts();`.
- Render content from the model's partial, `view("{table}.partials.{morph}", data! { model })`, the same one the page includes, so streams and pages can't drift. `view(..).fragment("block")` renders one block of a page.
- Target models directly: `stream::replace(&comment, …)` and `stream::remove(&comment)` use `comment.dom_id()`. New models go into the element named after the table, `#comments`. The partial's root element needs `id="{{ dom_id(comment) }}"`.
- Strings are escaped. Pass `Html::raw(…)` only for HTML you built safely, and prefer views.
- Send several changes with `turbo::streams([...])`, such as appending a comment, updating a counter and clearing the form.
- To tell **other** pages about a change, broadcast instead (see `turbo-broadcasting`).

## References

Find the installed references with `.agents/skills/turbo-basics/scripts/app-skills-path.sh`, then read `<path>/turbo-streams/references/responses.md` for every builder and recipes: creating, updating and deleting with streams, clearing a form, and custom actions. Lines in their Rust snippets that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs, and Turbo's handbook at https://turbo.hotwired.dev/handbook/streams.
