# Turbo for Laravel Rust

[Turbo](https://turbo.hotwired.dev) for [Laravel Rust](https://laravel.com/rust) applications: Turbo Streams, Turbo
Frames, broadcasting over Reverb and Hotwire Native.

> **Work in progress.** The design lives in [`SPEC.md`](SPEC.md), and each part lands in its own pull request.

## Installation

```shell
cargo add turbo-laravel-rust --git https://github.com/hotwired-laravel/turbo-laravel-rust
```

Register the service provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(turbo::TurboServiceProvider);
    })
```

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `TURBO_NATIVE_ROUTES` | `true` | Register the Hotwire Native historical location routes. |
| `TURBO_FRAME_REDIRECTS` | `true` | Send failed validation redirects from Turbo Frame requests to the form route. |

## License

Turbo for Laravel Rust is open-sourced software licensed under the [MIT license](LICENSE.md).
