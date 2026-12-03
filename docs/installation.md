---
extends: _layouts.rust-docs
title: Installation
description: Install Turbo Laravel in your Laravel Rust app
order: 2
---

# Installation

Turbo Laravel can be installed with Cargo:

```shell
cargo add turbo-laravel
```

The package is called `turbo-laravel`, but your code imports it as `turbo`, as in `use turbo::stream;`.

Next, register the service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(turbo::TurboServiceProvider);
    });
```

The provider adds the Turbo [middleware](/rust/docs/validation-response-redirects) to the `web` group, registers the [template helpers](/rust/docs/helpers) and the [Hotwire Native routes](/rust/docs/hotwire-native), and, in the `local` and `testing` environments, the `turbo:install` and `turbo:skills` commands.

## The frontend

After registering the provider, run the `turbo:install` command:

```shell
laravel turbo:install
```

It sets up your frontend for Turbo:

- installs `@hotwired/turbo`, `laravel-echo` and `pusher-js` with the package manager your lockfile names (npm, pnpm, yarn or bun);
- writes the `turbo-echo-stream-source` custom element, which connects [broadcasts](/rust/docs/broadcasting) to Turbo, to `resources/js/elements/`;
- writes a `resources/js/echo.js` configured for [Reverb](https://laravel.com/rust/docs/broadcasting), and adds the `VITE_REVERB_*` variables to your `.env` files;
- imports Turbo, Echo and the element from your entry file, `resources/js/app.{ts,tsx,js,jsx}`;
- adds the [CSRF meta tag](/rust/docs/csrf) to `resources/views/app.html`;
- publishes the [agent skills](#agent-skills).

Running it again changes nothing, so it's safe to run on an existing app. It takes a few flags:

| Flag | Effect |
| --- | --- |
| `--without-broadcasting` | Leaves out Echo, for apps that don't broadcast streams. |
| `--without-skills` | Doesn't publish the agent skills. |
| `--force` | Replaces the stream source element if it exists. |
| `--no-install` | Doesn't install the npm packages. |

If your app already configures Echo, the command leaves that setup alone. The stream source element needs `window.Echo`, so make sure your setup sets it.

### Setting up the frontend by hand

If you'd rather set things up yourself, install the packages:

```shell
npm install @hotwired/turbo laravel-echo pusher-js
```

Copy [`turbo-echo-stream-source.js`](https://github.com/hotwired-laravel/turbo-laravel-rust/blob/0.x/resources/js/turbo-echo-stream-source.js) to `resources/js/elements/` and [`echo.js`](https://github.com/hotwired-laravel/turbo-laravel-rust/blob/0.x/resources/js/echo.js) to `resources/js/`, and import them from your entry file:

```js
// resources/js/app.js
import '@hotwired/turbo'
import './echo'
import './elements/turbo-echo-stream-source'
```

Then add the [CSRF meta tag](/rust/docs/csrf) to your layout.

## Agent skills

Turbo Laravel ships [Agent Skills](https://agentskills.io) that teach coding agents how to build with Turbo in a Laravel Rust app. `turbo:install` publishes them, and you may publish them on their own:

```shell
laravel turbo:skills
```

The command writes the skills to `.agents/skills/turbo-*`, next to the skills your app came with, and adds a short Turbo Laravel section to your `AGENTS.md`. The skills read their detailed references from the installed crate, so they always match your version. If your app has no `AGENTS.md`, the command says so, and you may point your agent's instructions at the skills yourself.

The package manages these files: run `laravel turbo:skills` again after updating the crate with `cargo update`, and don't edit them by hand. Write your own skill for notes about your app.

## Configuration

Turbo Laravel reads two environment variables:

| Variable | Default | Description |
| --- | --- | --- |
| `TURBO_NATIVE_ROUTES` | `true` | Registers the [Hotwire Native](/rust/docs/hotwire-native) historical location routes. |
| `TURBO_FRAME_REDIRECTS` | `true` | Sends failed validations inside a Turbo Frame to the form's page. See [Validation Response](/rust/docs/validation-response-redirects). |

You may also change them in `src/app.rs`:

```rust,no_run
use laravel::Application;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<turbo::TurboConfig>().native_routes = false;
    });
```
