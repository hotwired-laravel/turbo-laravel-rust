use laravel::broadcast::{self, BroadcastFake};
use laravel::model::{self, create, model, update};
use laravel::testing::prelude::*;
use turbo::Broadcasting;
use turbo::broadcast::EVENT_NAME;

#[turbo::record_identifier]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub slug: String,
}

// With `#[turbo::record_identifier]` as well, the model is identified once.
#[turbo::record_identifier]
#[turbo::broadcasts(to = Post)]
#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}

// `#[turbo::broadcasts]` identifies the model on its own.
#[turbo::broadcasts(partial = "notes.partials.card", target = "board", action = prepend, public)]
#[model]
pub struct Note {
    pub id: i64,
    pub body: String,
}

// `manual` keeps the options for `Broadcasting`, without broadcasting on model events.
#[turbo::broadcasts(to = Post, manual)]
#[model(table = "comments")]
pub struct Remark {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
}

fn app() -> Application {
    Application::configure()
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/app"))
        .with_providers(|providers| {
            providers.add(turbo::TurboServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .refresh_database()
        .with_events(|events, _| {
            events.discover(env!("CARGO_CRATE_NAME"));
        })
        .create()
}

fn messages(fake: &BroadcastFake) -> Vec<(Vec<String>, String)> {
    fake.broadcast_named(EVENT_NAME)
        .into_iter()
        .map(|broadcast| {
            (
                broadcast.channels,
                broadcast.payload["message"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[laravel::test(app = app)]
async fn creating_updating_and_deleting_broadcast_streams(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;

    let mut comment = create!(Comment {
        post_id: post.id,
        body: "First"
    })
    .await?;
    update!(comment { body: "Edited" }).await?;
    let id = comment.id;
    comment.delete().await?;

    let channel = vec![format!("private-posts.{}", post.id)];
    assert_eq!(
        messages(&fake),
        [
            (
                channel.clone(),
                format!(
                    r#"<turbo-stream action="append" target="comments"><template><div id="comment_{id}">First</div></template></turbo-stream>"#
                ),
            ),
            (
                channel.clone(),
                format!(
                    r#"<turbo-stream action="replace" target="comment_{id}"><template><div id="comment_{id}">Edited</div></template></turbo-stream>"#
                ),
            ),
            (
                channel,
                format!(r#"<turbo-stream action="remove" target="comment_{id}"></turbo-stream>"#)
            ),
        ]
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn options_change_the_partial_target_action_and_channel(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();

    let note = create!(Note { body: "Hi" }).await?;

    assert_eq!(
        messages(&fake),
        [(
            vec![format!("notes.{}", note.id)],
            format!(
                r#"<turbo-stream action="prepend" target="board"><template><li id="note_{}" class="card">Hi</li></template></turbo-stream>"#,
                note.id
            ),
        )]
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn quiet_changes_dont_broadcast(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();

    model::without_events(async { create!(Note { body: "Hi" }).await }).await?;

    assert!(messages(&fake).is_empty());
    Ok(())
}

fn bodies(fake: &BroadcastFake) -> Vec<String> {
    messages(fake).into_iter().map(|(_, message)| message).collect()
}

#[laravel::test(app = app)]
async fn models_broadcast_streams_by_hand(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let comment = model::without_events(async {
        create!(Comment {
            post_id: post.id,
            body: "Hi"
        })
        .await
    })
    .await?;
    let id = comment.id;
    let fake = broadcast::fake();

    comment.broadcast_append().await?;
    comment.broadcast_prepend().await?;
    comment.broadcast_before("comment_1").await?;
    comment.broadcast_after("comment_1").await?;
    comment.broadcast_replace().morph().await?;
    comment.broadcast_update().await?;
    comment.broadcast_remove().await?;
    comment.broadcast_refresh().await?;
    comment.broadcast_action("highlight").attr("color", "yellow").await?;
    comment.broadcast_action("append").content("x").await?;

    let partial = format!(r#"<template><div id="comment_{id}">Hi</div></template>"#);
    assert_eq!(
        bodies(&fake),
        [
            format!(r#"<turbo-stream action="append" target="comments">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="prepend" target="comments">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="before" target="comment_1">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="after" target="comment_1">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="replace" target="comment_{id}" method="morph">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="update" target="comment_{id}">{partial}</turbo-stream>"#),
            format!(r#"<turbo-stream action="remove" target="comment_{id}"></turbo-stream>"#),
            r#"<turbo-stream action="refresh"></turbo-stream>"#.to_owned(),
            format!(r#"<turbo-stream action="highlight" target="comment_{id}" color="yellow"></turbo-stream>"#),
            r#"<turbo-stream action="append" target="comments"><template>x</template></turbo-stream>"#.to_owned(),
        ]
    );
    assert!(
        messages(&fake)
            .iter()
            .all(|(channels, _)| channels == &[format!("private-posts.{}", post.id)])
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn manual_broadcasts_can_go_elsewhere_and_be_cancelled(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let note = model::without_events(async { create!(Note { body: "Hi" }).await }).await?;
    let fake = broadcast::fake();

    note.broadcast_remove().to(&post).await?;
    note.broadcast_remove().cancel_if(true).await?;

    assert_eq!(messages(&fake)[0].0, [format!("private-posts.{}", post.id)]);
    assert_eq!(messages(&fake).len(), 1);
    Ok(())
}

#[laravel::test(app = app)]
async fn record_identifiers_broadcast_with_the_defaults(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let fake = broadcast::fake();

    post.broadcast_replace().await?;

    assert_eq!(
        messages(&fake),
        [(
            vec![format!("private-posts.{}", post.id)],
            format!(
                r#"<turbo-stream action="replace" target="post_{0}"><template><article id="post_{0}">Hello</article></template></turbo-stream>"#,
                post.id
            ),
        )]
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn manual_models_dont_broadcast_on_events(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let fake = broadcast::fake();

    let remark = create!(Remark {
        post_id: post.id,
        body: "Hi"
    })
    .await?;
    assert!(messages(&fake).is_empty());

    remark.broadcast_remove().await?;
    assert_eq!(
        messages(&fake),
        [(
            vec![format!("private-posts.{}", post.id)],
            format!(
                r#"<turbo-stream action="remove" target="remark_{}"></turbo-stream>"#,
                remark.id
            ),
        )]
    );
    Ok(())
}
