# Turbo Drive

## Navigation

- **Application visits** (`advance` pushes a history entry, `replace` changes the current one) come from link clicks and `Turbo.visit()`.
- **Restoration visits** come from Back and Forward. Turbo shows the cached copy, then fetches a fresh one.

## Form submissions

1. Turbo sends the form with `fetch`, with `Accept: text/vnd.turbo-stream.html, text/html, application/xhtml+xml`.
2. The handler redirects. turbo-laravel's middleware turns a `302` into a `303`, so Turbo follows it with a `GET`.
3. Turbo renders the page it was redirected to.

A handler may instead answer with Turbo Streams when `request.wants_turbo_stream()` (see `turbo-streams`). Failed validations redirect back with the errors, which `error()` and `old()` read in the template.

## Page refreshes and morphing

In the layout's `<head>`:

```jinja
{{ turbo_refreshes_with(method="morph", scroll="preserve") }}
```

With `morph`, a redirect to the current URL, or a `refresh` stream, morphs the page instead of replacing it. Focus, scroll positions and form state survive. Mark elements Turbo should leave alone during a morph with `data-turbo-permanent`.

## Cache and visit control

Per page, in the `<head>`:

```jinja
{{ turbo_exempts_page_from_cache() }}    {# never cache this page #}
{{ turbo_exempts_page_from_preview() }}  {# cache it, but don't show it as a preview #}
{{ turbo_page_requires_reload() }}       {# always load this page with a full reload #}
{{ turbo_page_view_transition() }}       {# animate between pages with the View Transitions API #}
```

With laravel's template inheritance, put a `{% block head %}{% endblock %}` in the layout's `<head>`, and fill it in the pages that need these.

## Attributes

```html
<!-- Leave Turbo out of a link, a form, or everything inside an element -->
<a href="/export.csv" data-turbo="false">Download</a>
<div data-turbo="false">
    <a href="/regular">Regular navigation</a>
    <a href="/turbo-again" data-turbo="true">Turbo again</a>
</div>

<!-- Replace the current history entry instead of pushing one -->
<a href="/posts?page=2" data-turbo-action="replace">Next</a>

<!-- Reload open pages when the asset changes after a deploy -->
<script type="module" src="/build/app.js" data-turbo-track="reload"></script>

<!-- Keep an element across navigations: it needs the same id on both pages -->
<div id="player" data-turbo-permanent><audio src="/music.mp3"></audio></div>

<!-- Prefetching on hover is on by default -->
<a href="/heavy" data-turbo-prefetch="false">Heavy page</a>

<!-- Ask before following a link or submitting a form -->
<a href="/posts/1" data-turbo-method="delete" data-turbo-confirm="Delete this post?">Delete</a>
```

Prefer a real `<form>` with a hidden `_method` field to `data-turbo-method`, so it works without JavaScript.

## Progress bar

Turbo shows a progress bar for visits that take longer than 500ms. Style it with CSS:

```css
.turbo-progress-bar {
    height: 3px;
    background-color: #3b82f6;
}
```

## Events

Run page setup on `turbo:load`, which fires after every visit, instead of `DOMContentLoaded`:

```js
document.addEventListener('turbo:load', () => {
    // ...
})
```
