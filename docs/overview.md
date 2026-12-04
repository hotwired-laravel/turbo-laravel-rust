---
extends: _layouts.rust-docs
title: Overview
description: A quick overview of Hotwire
order: 3
---

# Overview

It's highly recommended that you read the [Turbo Handbook](https://turbo.hotwired.dev/handbook/introduction) before continuing. However, we'll provide a quick intro here and link to the Turbo documentation when relevant.

Turbo is the heart of Hotwire. In essence, it's a JavaScript library that turns regular web applications (aka. multi-page web applications) into something that _feels_ like a single-page application (SPA).

It provides a set of components that allow us to build modern web applications with minimal JavaScript. It relies on sending **H**TML **O**ver **T**he **Wire** (hence the name) instead of JSON, which is how JavaScript-heavy web applications are typically built, consuming some sort of JSON API.

That fits Laravel Rust well: your handlers already render [MiniJinja templates](https://laravel.com/rust/docs/views), and Turbo makes those server-rendered pages feel instant.

## Turbo Drive

When Turbo is started in the browser, it intercepts link clicks and form submissions and converts them into fetch requests (aka. AJAX) instead of letting the browser do a full page refresh. The component in Turbo that handles this behavior is called [Turbo Drive](https://turbo.hotwired.dev/handbook/drive).

Turbo Drive does the heavy lifting of the _SPA feel_ in our application. Just by turning it on, the improvement in [perceived performance](https://developer.mozilla.org/en-US/docs/Learn_web_development/Extensions/Performance/Perceived_performance) should be noticeable. By default, Turbo _replaces_ the contents of the page's `<body>` tag with the one from the response to the link click or form submission.

Since Turbo 8, we can also instruct Turbo to [_morph_ the page](https://turbo.hotwired.dev/handbook/page_refreshes) instead of just replacing its contents, by adding meta tags to the pages where we want it enabled:

```html
<meta name="turbo-refresh-method" content="morph">
<meta name="turbo-refresh-scroll" content="preserve">
```

Turbo Laravel provides a template function that renders these tags for you, and checks their values:

```jinja
{{ turbo_refreshes_with(method="morph", scroll="preserve") }}
```

## Turbo Frames

Turbo Drive does a lot for us, and with _morphing_ it gets even more powerful, but sometimes you may want to [decompose a page into independent sections](https://turbo.hotwired.dev/handbook/frames). For these use cases, Turbo offers _Turbo Frames_.

Turbo Frames are custom HTML tags that Turbo provides. You can think of them as "modern iframes", if you will. When link clicks or form submissions happen inside a Turbo Frame, instead of replacing or morphing the entire page, Turbo only updates that specific Turbo Frame's content. It does so by extracting the _matching Turbo Frame_ (one with the same DOM ID) from the response.

Here's how you can use Turbo Frames:

```html
<turbo-frame id="my_frame">
    <h1>Hello, World!</h1>

    <a href="/somewhere">Click me</a>
</turbo-frame>
```

You may want a Turbo Frame to fetch its contents immediately instead of waiting for a user interaction. For that, add a `src` attribute with the URL Turbo should fetch the content from. This technique is called [lazy-loading Turbo Frames](https://turbo.hotwired.dev/handbook/frames#lazy-loading-frames). Add `loading="lazy"` so Turbo only fetches the content when the frame becomes visible:

```jinja
<turbo-frame id="my_frame" src="{{ route("posts::index") }}" loading="lazy">
    <p>Loading...</p>
</turbo-frame>
```

You may also trigger a Turbo Frame with forms and links that are _outside_ of the frame tag by adding a `data-turbo-frame` attribute to the link, form, or submit button, passing the ID of the Turbo Frame:

```html
<div>
    <a href="/somewhere" data-turbo-frame="my_frame">I'm a link</a>

    <turbo-frame id="my_frame">
        ...
    </turbo-frame>
</div>
```

## Turbo Streams

Turbo Drive and Turbo Frames allow us to build A LOT of different kinds of interactions. However, sometimes you may want to update multiple sections of a page after a form submission, for instance. For those use cases, Turbo provides another custom HTML tag called [Turbo Streams](https://turbo.hotwired.dev/handbook/streams).

Turbo annotates the form submissions it intercepts, which tells our back-end application that Turbo is _on_, so we can return a special type of response that only contains Turbo Streams. Turbo does so by adding the `text/vnd.turbo-stream.html` [MIME type](https://developer.mozilla.org/en-US/docs/Web/HTTP/MIME_types/Common_types) to the [`Accept` header](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Accept).

Turbo Streams allow for more fine-grained control over page updates. For instance, here's a Turbo Stream that appends a new comment to a comments section:

```html
<turbo-stream action="append" target="comments">
    <template>
        ...
    </template>
</turbo-stream>
```

The `append` action adds the contents of the `<template>` tag to the element whose DOM ID matches the `target` attribute, so `#comments` in this case.

There are 8 _default_ Turbo Stream actions in Turbo:

| Action | Description |
|---|---|
| `append` | Appends the contents of the `<template>` tag into the target or targets |
| `prepend` | Prepends the contents of the `<template>` tag to the target or targets |
| `update` | Updates the target or targets with the contents of the `<template>` tag (keeps the targeted elements around) |
| `replace` | Replaces the target or targets with the contents of the `<template>` tag (actually removes the targets) |
| `before` | Inserts the contents of the `<template>` tag _before_ the targeted elements |
| `after` | Inserts the contents of the `<template>` tag _after_ the targeted elements |
| `remove` | Removes the targeted elements (doesn't require a `<template>` tag) |
| `refresh` | Signals Turbo Drive to do a page refresh (requires neither a `<template>` tag nor a target) |

All the default actions, except `refresh`, require a `target` or a `targets` attribute. The `target` attribute expects the DOM ID of the target element, while the `targets` attribute expects a CSS selector matching the target element(s).

Turbo also allows us to create our own [custom actions](https://turbo.hotwired.dev/handbook/streams#custom-actions):

```js
import { StreamActions } from "@hotwired/turbo"

StreamActions.log = function () {
  console.log(this.getAttribute("message"))
}
```

Which we can use like so:

```html
<turbo-stream action="log" message="Hello World"></turbo-stream>
```

So far, this has all been vanilla Hotwire and Turbo. In Rust, each of these actions is a function that returns a stream, which is also a response:

```rust
use turbo::stream;

let stream = stream::append("comments", "Hello, World!");

assert_eq!(
    stream.render()?.into_string(),
    r#"<turbo-stream action="append" target="comments"><template>Hello, World!</template></turbo-stream>"#,
);
# Ok::<(), laravel::Error>(())
```

The rest of these docs cover what Turbo Laravel adds on top: [Turbo Streams](/rust/docs/turbo-streams) from your handlers, [broadcasting](/rust/docs/broadcasting) them over WebSockets, [template helpers](/rust/docs/helpers), the [middleware](/rust/docs/validation-response-redirects) that keeps redirects working with Turbo, [Hotwire Native](/rust/docs/hotwire-native) and [testing](/rust/docs/testing).

## Stimulus

Turbo covers navigation and page updates. For the sprinkles of JavaScript behavior a page still needs, such as toggling a menu or copying to the clipboard, Hotwire's companion is [Stimulus](https://stimulus.hotwired.dev). Turbo Laravel doesn't wrap it, but [Stimulus Laravel](https://github.com/hotwired-laravel/stimulus-laravel-rust) sets it up for you: `cargo add stimulus-laravel`, register `stimulus::StimulusServiceProvider`, then run `laravel stimulus:install` to install Stimulus and register your controllers automatically, and `laravel stimulus:make hello` to make a new controller. For writing controllers, follow the Stimulus handbook.
