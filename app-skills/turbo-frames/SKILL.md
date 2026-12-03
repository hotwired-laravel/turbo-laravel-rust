---
name: turbo-frames
description: >-
  Develops with Turbo Frames for scoped navigation and lazy loading in a Laravel Rust app. Activates when using the
  `frame` macro from "turbo::components" or the <turbo-frame> element; targeting frames with data-turbo-frame or
  `_top`; lazy loading frames with src and loading="lazy"; promoting frame navigations with data-turbo-action;
  detecting frame requests with turbo_frame() or was_from_turbo_frame(); rendering only a frame's block with view
  fragments; handling failed validations inside frames, redirect_frame_failures or without_frame_redirects; or when
  the user mentions Turbo Frames, inline editing, lazy loading or sub-resources.
---

<!-- Managed by turbo-laravel. Run `laravel turbo:skills` to update it, and add your own skill for app-specific notes. -->

# Turbo Frames

A `<turbo-frame>` scopes navigation: links and forms inside it fetch a page, and Turbo swaps in the frame with the **same ID** from the response, leaving the rest of the page alone. Use frames for inline editing, lazy-loaded sections and forms that open in place.

## Rules

- The page a frame navigates to must render a frame with the same ID. Use the same `frame(model, "prefix")` call, or `dom_id`, on both pages.
- Frame targets are regular pages: a resource's `create` or `edit` handler renders the whole page, and Turbo extracts the frame. They also work on their own, in a new tab. Render only the frame's block with `view(..).fragment_if(request.turbo_frame().is_some(), "content")` when the rest of the page is expensive.
- A failed validation inside a frame redirects to the form's page (`store` → `create`, `update` → `edit`), thanks to the middleware, so the form shows its errors in the frame. For forms outside that convention, map them with `turbo::Middleware::new().redirect_frame_failures(from, to)`.
- After a successful submission inside a frame, redirect to a page that also renders the frame, or break out with `data-turbo-frame="_top"` (on the form, or `target="_top"` on the frame), or answer with Turbo Streams.
- A response without the matching frame shows "Content missing" in the frame. That usually means the target page doesn't render the frame, or uses a different ID.

## References

Find the installed references with `.agents/skills/turbo-basics/scripts/app-skills-path.sh`, then read `<path>/turbo-frames/references/frames.md` for recipes: inline editing, lazy loading, targeting other frames and failed validations. Lines in their Rust snippets that start with `# ` are setup the snippet needs to compile, such as model stubs (rustdoc's hidden lines). Leave them out when writing app code.

The full guides are at https://turbo-laravel.com/rust/docs, and Turbo's handbook at https://turbo.hotwired.dev/handbook/frames.
