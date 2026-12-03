# Testing Turbo

```rust,no_run
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;
```

## Requests

| Helper | Sends |
| --- | --- |
| `.turbo()` | `Accept: text/vnd.turbo-stream.html, text/html, application/xhtml+xml`, so `wants_turbo_stream()` is `true` |
| `.from_turbo_frame("comments")` | `Turbo-Frame: comments` |
| `.native()` | a Hotwire Native `User-Agent` |

## Stream responses

```rust,no_run
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;

#[laravel::test]
async fn posting_a_comment_streams_it(app: Application) {
    app.post("/posts/1/comments")
        .turbo()
        .form([("body", "Hello World")])
        .await
        .assert_turbo_stream()
        .count(2)
        .has(|stream| stream.action("append").target("comments").see("Hello World"))
        .has(|stream| stream.action("replace").target("new_comment_post_1"))
        .missing(|stream| stream.action("remove"));
}

#[laravel::test]
async fn browsers_get_a_redirect(app: Application) {
    app.post("/posts/1/comments")
        .form([("body", "Hello World")])
        .await
        .assert_not_turbo_stream()
        .assert_redirect_to("/posts/1");
}
```

`assert_turbo_stream()` checks a `200` with the Turbo Stream content type. A stream matches when it meets every condition:

| Condition | Matches |
| --- | --- |
| `action("append")` | the action |
| `target("comments")` | the `target` attribute |
| `targets(".comment")` | the `targets` attribute |
| `attr("method", "morph")` | any attribute |
| `see("Hello World")` | text in the content, unescaped |

`has` needs a match, `missing` needs none, `count` checks the number of streams. Failures list the streams the response had.

## Frames

```rust,no_run
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;

#[laravel::test]
async fn failed_edits_in_the_frame_go_back_to_the_form(app: Application) {
    app.put("/posts/1")
        .from_turbo_frame("post_1")
        .form([("title", "")])
        .await
        .assert_redirect_to("/posts/1/edit");
}
```

## Hotwire Native

```rust,no_run
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;

#[laravel::test]
async fn native_apps_recede_after_creating_a_tray(app: Application) {
    app.post("/trays")
        .native()
        .form([("name", "Inbox")])
        .await
        .assert_redirect_recede();
}
```

`assert_redirect_resume()` and `assert_redirect_refresh()` check the other signals.

## Broadcasts

```rust,no_run
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::broadcasts(to = Post)] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }

#[laravel::test]
async fn comments_broadcast_their_changes(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();

    let mut comment = create!(Comment { post_id: 1, body: "Hello World" }).await?;
    update!(comment { body: "Edited" }).await?;

    broadcasts
        .assert_turbo_stream_broadcasted(|stream| {
            stream.channel("private-posts.1").action("append").target("comments").see("Hello World")
        })
        .assert_turbo_stream_broadcasted_times(1, |stream| stream.action("replace").see("Edited"));

    Ok(())
}

#[laravel::test]
async fn quiet_changes_dont_broadcast(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();

    create!(Comment { post_id: 1, body: "Imported" }).quietly().await?;

    broadcasts.assert_no_turbo_stream_broadcasted();
    Ok(())
}
```

`channel(…)` matches the full channel name, with its `private-` or `presence-` prefix. Tests run queued jobs right away, so queued broadcasts reach the fake.
