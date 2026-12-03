## Turbo Laravel

- This app uses [Turbo](https://turbo.hotwired.dev) through the `turbo-laravel` crate, imported as `turbo`. Handlers render MiniJinja templates under `resources/views`, and Turbo makes those pages feel like a single-page app by sending HTML over the wire, with minimal JavaScript.
- It covers Turbo Drive, Turbo Frames, Turbo Streams, broadcasting streams over Reverb and Laravel Echo, and Hotwire Native, with helpers for templates, requests and tests.
- IMPORTANT: Activate the `turbo-basics` skill when starting a feature, and to learn the template functions, `dom_id`, request helpers and Hotwire Native.
- IMPORTANT: Activate the `turbo-drive` skill for navigation, redirects after forms, page morphing and caching.
- IMPORTANT: Activate the `turbo-frames` skill when dealing with sub-resources or sections of the page that update independently, such as inline editing or lazy loading.
- IMPORTANT: Activate the `turbo-streams` skill when a form submission should change parts of the page.
- IMPORTANT: Activate the `turbo-broadcasting` skill for real-time updates, model broadcasting and channels.
- IMPORTANT: Activate the `turbo-testing` skill when writing tests for Turbo-specific behavior.
- turbo-laravel manages the `.agents/skills/turbo-*` skills and this section: run `laravel turbo:skills` to update them after `cargo update`, instead of editing them.
