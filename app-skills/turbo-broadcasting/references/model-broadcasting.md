# Model broadcasting

## The attribute

Write `#[turbo::broadcasts]` **above** `#[model]`:

```rust,no_run
use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }

#[turbo::broadcasts(to = Post)]
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}
```

| Event | Stream | Listener |
| --- | --- | --- |
| Created | `append` `view("comments.partials.comment", { comment })` into `#comments` | queued, reloads the model |
| Updated | `replace` `#comment_7` with the partial | queued, reloads the model |
| Deleted | `remove` `#comment_7` | after the commit |

The page subscribes with `{{ turbo_stream_from(post) }}` and renders the list in `<div id="comments">`, with each comment's partial rooted at `<div id="{{ dom_id(comment) }}">`.

## Options

| Option | Effect |
| --- | --- |
| `to = Post` | Broadcast on the parent's channel, `posts.{post_id}`. Without it, the model's own channel. |
| `foreign_key = "author_id"` | The column `to` reads, when it isn't `{parent}_id`. |
| `partial = "comments.partials.card"` | Another partial (default `{table}.partials.{morph}`). |
| `target = "post_comments"` | Where new models go (default: the table name). |
| `action = prepend` | New models go first. |
| `refresh` | A `refresh` stream on every change, instead of append/replace/remove. |
| `public`, `presence` | The channel's kind (default private). |
| `manual` | No automatic broadcasts. The other options still apply to the methods below. `manual` can't be combined with `action` or `refresh`. |

```rust,no_run
use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Board { pub id: i64 }

#[turbo::broadcasts(to = Board, partial = "notes.partials.card", action = prepend, public)]
#[model]
pub struct Note {
    pub id: i64,
    pub board_id: i64,
    pub body: String,
}
```

## Broadcasting by hand

The `Broadcasting` trait gives models with the attribute these methods. Each returns a pending broadcast, so it chains like `broadcast_to`:

```rust,no_run
use turbo::Broadcasting;
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::broadcasts(to = Post, manual)] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String, pub draft: bool }
# async fn example(comment: Comment, other_post: Post) -> laravel::Result<()> {

comment.broadcast_append().await?;                  // into the target, with the partial
comment.broadcast_prepend().await?;
comment.broadcast_before("comment_3").await?;
comment.broadcast_after("comment_3").await?;
comment.broadcast_replace().morph().await?;         // #comment_7
comment.broadcast_update().await?;
comment.broadcast_remove().await?;
comment.broadcast_refresh().await?;
comment.broadcast_action("highlight").attr("color", "yellow").await?; // a custom action, on #comment_7
comment.broadcast_append().to(&other_post).to_others().cancel_if(comment.draft).await?;
# Ok(()) }
```

## Skipping broadcasts

```rust,no_run
use laravel::model::{create, update};
# use laravel::model::model;
# #[turbo::record_identifier] #[model] pub struct Post { pub id: i64 }
# #[turbo::broadcasts(to = Post)] #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
# async fn example(mut comment: Comment) -> laravel::Result<()> {

create!(Comment { post_id: 1, body: "Imported" }).quietly().await?;
update!(comment { body: "Edited" }).quietly().await?;
comment.delete_quietly().await?;
# Ok(()) }
```

## Pitfalls

- The attribute must sit **above** `#[model]`. Below it, the build fails with "write it above `#[model]`".
- The partial must exist, under the model's morph name: `comments/partials/comment.html` renders with `comment`.
- Without a queue worker, created and updated broadcasts wait in the queue. Deleted ones are sent after the commit.
- A model with `#[turbo::broadcasts]` doesn't need `#[turbo::record_identifier]`.
