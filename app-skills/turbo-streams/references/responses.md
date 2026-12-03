# Turbo Stream responses

## Builders

```rust,no_run
use laravel::view::{Html, data, view};
use turbo::stream;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64 }
# fn example(post: Post, comment: Comment, html: Html) {

stream::append("comments", view("comments.partials.comment", data! { comment }));
stream::prepend("comments", html.clone());
stream::replace(&post, html.clone());     // target = post.dom_id()
stream::update("comments_count", "3");    // text, escaped
stream::before("comment_7", html.clone());
stream::after("comment_7", html);
stream::remove(&comment);
stream::refresh();

stream::remove_all(".notification");      // every action but refresh has an _all variant, with a CSS selector
stream::update_all(".unread", "0");

stream::replace("comment_7", "…").morph();       // method="morph"
stream::refresh().morph().preserve_scroll();      // method="morph" scroll="preserve"
stream::action("highlight").target("comment_7").attr("color", "yellow"); // a custom action
# }
```

Every stream has `target`, `targets`, `content` and `attr`. Content is a `View`, `Html` or a string (escaped). A `Stream` and `Streams` are responses: return them, or call `.into_response()` when the handler returns `Response`.

They render to the HTML Turbo reads:

```rust
use turbo::stream;

assert_eq!(
    stream::update("comments_count", "3").render()?.into_string(),
    r#"<turbo-stream action="update" target="comments_count"><template>3</template></turbo-stream>"#,
);
# Ok::<(), laravel::Error>(())
```

## Creating: append and reset the form

```rust,no_run
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use turbo::{DomId, RequestExt, stream};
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
        return Ok(turbo::streams([
            stream::append("comments", view("comments.partials.comment", data! { comment })),
            stream::replace(post.dom_id_with("new_comment"), view("comments.partials.form", data! { post })),
        ])
        .into_response());
    }

    Ok(redirect!(posts::show, post.id).into_response())
}
```

The form partial renders `<form id="{{ dom_id(post, 'new_comment') }}" …>`, so replacing it clears the textarea. If validation fails, laravel redirects back with the errors, as usual.

## Updating: replace the model's element

```rust,no_run
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use turbo::{RequestExt, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
# mod posts { pub async fn show() {} }

#[laravel::input]
#[validate(anyone)]
pub struct UpdateComment {
    #[validate(required, max_length(1000))]
    body: String,
}

pub async fn update(mut comment: Comment, input: ValidRequest<UpdateComment>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    update!(comment { body: form.body }).await?;

    if request.wants_turbo_stream() {
        return Ok(stream::replace(&comment, view("comments.partials.comment", data! { comment })).into_response());
    }

    Ok(redirect!(posts::show, comment.post_id).into_response())
}
```

## Deleting: remove the element

Build the stream before `delete()`, which takes the model:

```rust,no_run
use laravel::prelude::*;
use turbo::{RequestExt, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Comment { pub id: i64, pub post_id: i64 }
# mod posts { pub async fn show() {} }

pub async fn destroy(request: Request, comment: Comment) -> laravel::Result<Response> {
    let post_id = comment.post_id;
    let streams = turbo::streams([stream::remove(&comment), stream::update("flash", "Comment deleted.")]);
    comment.delete().await?;

    if request.wants_turbo_stream() {
        return Ok(streams.into_response());
    }

    Ok(redirect!(posts::show, post_id).into_response())
}
```

## Streams from a list

```rust,no_run
use turbo::{Streams, stream};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Notification { pub id: i64 }
# fn example(read: Vec<Notification>) {

let streams: Streams = read.iter().map(stream::remove).collect();
# }
```

## Custom actions

Register the action in JavaScript, then send it with `stream::action`:

```js
import { StreamActions } from '@hotwired/turbo'

StreamActions.highlight = function () {
    this.targetElements.forEach((element) => element.classList.add(this.getAttribute('color')))
}
```

```rust
use turbo::stream;

let stream = stream::action("highlight").target("comment_7").attr("color", "yellow");

assert_eq!(
    stream.render()?.into_string(),
    r#"<turbo-stream action="highlight" target="comment_7" color="yellow"></turbo-stream>"#,
);
# Ok::<(), laravel::Error>(())
```
