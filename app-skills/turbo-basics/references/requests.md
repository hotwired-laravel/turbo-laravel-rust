# Requests and the middleware

## Reading Turbo's headers

`turbo::RequestExt` adds Turbo's headers to laravel's `Request`:

```rust,no_run
use laravel::http::Request;
use turbo::RequestExt;

# fn example(request: Request) {
request.wants_turbo_stream();             // `Accept` lists text/vnd.turbo-stream.html
request.turbo_frame();                    // Option<&str>, the `Turbo-Frame` header
request.was_from_turbo_frame("comments"); // the request came from this frame
request.turbo_request_id();               // Option<&str>, `X-Turbo-Request-Id`
request.is_native();                      // a Hotwire Native app sent it
# }
```

## A handler that serves Turbo and browsers

Respond with streams when Turbo asks for them, and redirect otherwise. Validated handlers take `ValidRequest<T>`, because `Valid<T>` and `Request` both read the body:

```rust,no_run
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use turbo::{RequestExt, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
# mod posts { pub async fn show() {} }

#[laravel::input]
#[validate(anyone)]
pub struct StoreComment {
    #[validate(required, max_length(1000))]
    body: String,
}

pub async fn store(post: Post, input: ValidRequest<StoreComment>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let comment = create!(Comment { post_id: post.id, body: form.body }).await?;

    if request.wants_turbo_stream() {
        return Ok(stream::append("comments", view("comments.partials.comment", data! { comment })).into_response());
    }

    Ok(redirect!(posts::show, post.id).into_response())
}
```

A handler without validation may take `Request` directly:

```rust,no_run
use laravel::prelude::*;
use turbo::{RequestExt, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64, pub post_id: i64 }
# mod posts { pub async fn show() {} }

pub async fn destroy(request: Request, comment: Comment) -> laravel::Result<Response> {
    let post_id = comment.post_id;
    let stream = stream::remove(&comment);
    comment.delete().await?;

    if request.wants_turbo_stream() {
        return Ok(stream.into_response());
    }

    Ok(redirect!(posts::show, post_id).into_response())
}
```

## The middleware

`turbo::TurboServiceProvider` prepends `turbo::Middleware` to the `web` group. It:

- turns a `302` after a Turbo form submission into a `303`, which Turbo needs to follow the redirect with a `GET`;
- redirects a failed validation inside a Turbo Frame to the form's page: `store` → `create`, `update` → `edit`, keeping the route's parameters;
- keeps `X-Turbo-Request-Id`, so `refresh` broadcasts skip the page that made the change;
- tells templates about Hotwire Native apps, for `is_native()`.

For forms outside the resource convention, replace the middleware in `src/app.rs`:

```rust,no_run
# mod posts { pub async fn publish() {} pub async fn review() {} }
use laravel::Application;

Application::configure()
    .with_middleware(|middleware, _| {
        middleware.web(|web| {
            web.remove::<turbo::Middleware>();
            web.prepend(turbo::Middleware::new().redirect_frame_failures(posts::publish, posts::review));
        });
    });
```

`turbo::Middleware::new().without_frame_redirects()`, or `TURBO_FRAME_REDIRECTS=false`, turns the frame redirects off. Keep the middleware **prepended**: it must run before the session starts.
