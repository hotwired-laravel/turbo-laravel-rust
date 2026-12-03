# Turbo Frames recipes

## Inline editing

The show page wraps the post in a frame. Its "Edit" link loads the edit page, whose matching frame replaces it:

```jinja
{# resources/views/posts/show.html #}
{% from "turbo::components" import frame %}

{% call frame(post) %}
    <h1>{{ post.title }}</h1>
    <a href="{{ route("posts::edit", post) }}">Edit</a>
{% endcall %}
```

```jinja
{# resources/views/posts/edit.html #}
{% extends "layouts.app" %}
{% from "turbo::components" import frame %}

{% block content %}
    {% call frame(post) %}
        <form action="{{ route("posts::update", post) }}" method="post">
            {{ csrf_field() }}
            <input type="hidden" name="_method" value="PUT">
            <input name="title" value="{{ old("title", post.title) }}">
            {% if error("title") %}<p>{{ error("title") }}</p>{% endif %}
            <button>Save</button>
            <a href="{{ route("posts::show", post) }}">Cancel</a>
        </form>
    {% endcall %}
{% endblock %}
```

The handlers are plain resource handlers. `update` redirects to `show`, which renders the same frame, so the frame shows the saved post:

```rust,no_run
use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64, pub title: String }
# mod posts { pub async fn show() {} }

#[laravel::input]
#[validate(anyone)]
pub struct UpdatePost {
    #[validate(required, max_length(255))]
    title: String,
}

pub async fn edit(post: Post) -> View {
    view("posts.edit", data! { post })
}

pub async fn update(mut post: Post, Valid(form): Valid<UpdatePost>) -> laravel::Result<Redirect> {
    update!(post { title: form.title }).await?;

    Ok(redirect!(posts::show, post.id))
}
```

If validation fails, the middleware redirects the frame to `posts::edit` with the errors and the old input, instead of back to the page around the frame.

## Lazy loading

A frame with `src` loads its content when the page loads, or when it scrolls into view with `loading="lazy"`:

```jinja
{% call frame(post, "comments", attrs={"src": route("comments::index", post), "loading": "lazy"}) %}
    <p>Loading comments…</p>
{% endcall %}
```

The `comments::index` page renders `frame(post, "comments")` with the list. Render only that block for frame requests:

```rust,no_run
use laravel::prelude::*;
use laravel::view::View;
use turbo::RequestExt;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64 }
# async fn comments_for(_: &Post) -> laravel::Result<Vec<Comment>> { Ok(vec![]) }

pub async fn index(request: Request, post: Post) -> laravel::Result<View> {
    let comments = comments_for(&post).await?;

    Ok(view("comments.index", data! { post, comments }).fragment_if(request.turbo_frame().is_some(), "content"))
}
```

## Targeting other frames and the page

```html
<!-- Load into another frame -->
<a href="/posts/1" data-turbo-frame="post_detail">Preview</a>

<!-- Navigate the whole page from inside a frame -->
<a href="/posts/1" data-turbo-frame="_top">Open</a>

<!-- Make every link and form in the frame navigate the page -->
<turbo-frame id="post_1" target="_top">…</turbo-frame>

<!-- Update the frame and push the URL to the history -->
<a href="/posts?page=2" data-turbo-frame="posts" data-turbo-action="advance">Next</a>
```

With the macro, pass these in `attrs`, as in `frame(post, attrs={"target": "_top"})`.

## Morphing a frame

`refresh="morph"` on a frame morphs its content when the page refreshes, instead of replacing it:

```jinja
{% call frame(post, "comments", attrs={"src": route("comments::index", post), "refresh": "morph"}) %}{% endcall %}
```

## Detecting frame requests

```rust,no_run
use laravel::http::Request;
use turbo::{DomId, RequestExt};
# use laravel::model::model;
# #[model] pub struct Post { pub id: i64 }
# fn example(request: Request, post: Post) {

if request.was_from_turbo_frame(&post.dom_id_with("comments")) {
    // ...
}
# }
```

## Failed validations outside the resource convention

The middleware maps `store` → `create` and `update` → `edit`. Map other handlers in `src/app.rs`:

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
