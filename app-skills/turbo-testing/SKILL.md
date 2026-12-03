---
name: turbo-testing
description: >-
  Tests Turbo features in a Laravel Rust app with turbo::testing. Activates when writing feature tests that send Turbo
  requests with .turbo(), .from_turbo_frame() or .native(); asserting responses with assert_turbo_stream() (count, has,
  missing), assert_not_turbo_stream(), assert_redirect_recede(), assert_redirect_resume() or assert_redirect_refresh();
  checking broadcasts with laravel::broadcast::fake() and assert_turbo_stream_broadcasted(),
  assert_turbo_stream_broadcasted_times() or assert_no_turbo_stream_broadcasted(); or when the user mentions testing
  Turbo, Turbo Streams, frames, Hotwire Native or broadcasts.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Testing Turbo

Turbo features are tested like the rest of the app: HTTP feature tests under `tests/` with laravel's test client. `turbo::testing` adds request helpers and assertions. Import both preludes:

```rust
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;
```

## Rules

- Test both paths of a handler that serves Turbo: `.turbo()` gets streams (`assert_turbo_stream()`), and a plain request gets the redirect (`assert_not_turbo_stream()` and `assert_redirect_to(…)`).
- Describe streams by action, target and visible text: `.has(|s| s.action("append").target("comments").see("Hi"))`. Don't compare whole HTML strings.
- Test failed validations inside frames with `.from_turbo_frame(id)`: they redirect to the form's page, such as `/posts/1/edit`.
- Test Hotwire Native handlers with `.native()` and `assert_redirect_recede()`, `assert_redirect_resume()` or `assert_redirect_refresh()`.
- For broadcasts, call `laravel::broadcast::fake()` first, then make the change and assert with `assert_turbo_stream_broadcasted(|s| s.channel("private-posts.1").action("append"))`. Channel names include the `private-` or `presence-` prefix.
- The tests' queue runs jobs right away, so queued model broadcasts show up in the fake without a worker.

## References

Find the installed references with `.agents/skills/turbo-basics/scripts/app-skills-path.sh`, then read `<path>/turbo-testing/references/testing.md` for every helper and complete tests. Lines in their Rust snippets that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs.
