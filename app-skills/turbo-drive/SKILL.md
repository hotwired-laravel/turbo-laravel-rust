---
name: turbo-drive
description: >-
  Develops with Turbo Drive for SPA-like navigation in a Laravel Rust app. Activates when configuring page morphing
  with turbo_refreshes_with; managing the cache with turbo_exempts_page_from_cache, turbo_exempts_page_from_preview or
  turbo_page_requires_reload; enabling view transitions with turbo_page_view_transition; working with data-turbo,
  data-turbo-track, data-turbo-permanent, data-turbo-preload or data-turbo-action attributes; handling redirects after
  form submissions; customizing the progress bar; or when the user mentions Turbo Drive, navigation, page morphing,
  prefetching or asset tracking.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Turbo Drive

Turbo Drive intercepts link clicks and form submissions to the same origin, sends them with `fetch`, replaces the `<body>` and merges the `<head>`. `window` and `document` persist across navigations, so the app feels like a single-page app with server-rendered HTML.

## Rules

- **Redirect after every successful non-`GET` form submission.** Turbo requires it. The turbo-laravel middleware turns laravel's `302`s into the `303 See Other` Turbo needs, so a plain `redirect!(…)` works.
- A failed validation redirects back with the errors, as in any laravel app, and Turbo renders that page. Inside a Turbo Frame, the middleware sends it to the form's page instead (see `turbo-frames`).
- Morphing (`turbo_refreshes_with(method="morph", scroll="preserve")`) makes redirects back to the same page keep scroll positions and form state. Turn it on in the layout when pages are refreshed often, such as with `refresh` broadcasts.
- JavaScript that runs on page load must listen for `turbo:load`, not `DOMContentLoaded`, since Turbo doesn't reload the page. Prefer Stimulus controllers, which connect and disconnect on their own.
- Mark `<script>` and `<link>` tags for built assets with `data-turbo-track="reload"`, so a deploy reloads open pages.
- Opt out with `data-turbo="false"` only for links Turbo can't handle, such as file downloads or other origins.

## References

Find the installed references with `.agents/skills/turbo-basics/scripts/app-skills-path.sh`, then read `<path>/turbo-drive/references/drive.md` for the attributes, the cache and morphing helpers, and the progress bar. Lines in their Rust snippets that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs, and Turbo's handbook at https://turbo.hotwired.dev/handbook/drive.
