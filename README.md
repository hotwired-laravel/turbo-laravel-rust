# Turbo Laravel for Rust

<p>
<a href="https://crates.io/crates/turbo-laravel"><img src="https://img.shields.io/crates/v/turbo-laravel" alt="Latest Version"></a>
<a href="https://docs.rs/turbo-laravel"><img src="https://img.shields.io/docsrs/turbo-laravel" alt="Documentation"></a>
<a href="LICENSE.md"><img src="https://img.shields.io/crates/l/turbo-laravel" alt="License"></a>
</p>

## Introduction

This package gives you a set of conventions to make the most out of [Hotwire](https://hotwired.dev/) in [Laravel Rust](https://laravel.com/rust): Turbo Streams, Turbo Frames, broadcasting over Reverb, model broadcasting and Hotwire Native, with an API that reads like the rest of your Rust code.

```rust
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use turbo::{RequestExt, stream};

pub async fn store(post: Post, input: ValidRequest<StoreComment>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let comment = create!(Comment { post_id: post.id, body: form.body }).await?;

    if request.wants_turbo_stream() {
        return Ok(stream::append("comments", view("comments.partials.comment", data! { comment })).into_response());
    }

    Ok(redirect!(posts::show, post.id).into_response())
}
```

#### Inspiration

This package was inspired by the [Turbo Rails gem](https://github.com/hotwired/turbo-rails) and is the Rust port of [Turbo Laravel](https://github.com/hotwired-laravel/turbo-laravel).

## Installation

```shell
cargo add turbo-laravel
```

Register the service provider in `src/app.rs`:

```rust
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(turbo::TurboServiceProvider);
    });
```

Then set up the frontend, and publish the agent skills:

```shell
laravel turbo:install
```

After updating the crate, run `laravel turbo:skills` to update the skills.

## Official Documentation

Documentation for Turbo Laravel for Rust can be found on the [Turbo Laravel website](https://turbo-laravel.com/rust/docs).

### Contributing

Please see [CONTRIBUTING](https://github.com/hotwired-laravel/turbo-laravel/blob/main/.github/CONTRIBUTING.md) for details.

### Security Vulnerabilities

Drop me an email at [tonysm@hey.com](mailto:tonysm@hey.com?subject=Security%20Vulnerability) if you want to report
security vulnerabilities.

### License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
