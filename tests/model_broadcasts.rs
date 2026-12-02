use laravel::broadcast::{self, BroadcastFake};
use laravel::model::{self, create, model, update};
use laravel::testing::prelude::*;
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
