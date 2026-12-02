mod common;

use laravel::broadcast;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use turbo::broadcast::EVENT_NAME;
use turbo::{channel, stream};

#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub slug: String,
}

#[model(table = "posts", route_key = "slug")]
pub struct Article {
    pub id: i64,
    pub title: String,
    pub slug: String,
}

fn app() -> Application {
    common::configure()
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .refresh_database()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/refresh", async || -> laravel::Result<&'static str> {
                    stream::refresh().broadcast_to("dashboard").await?;
                    Ok("ok")
                });
                route.post("/refresh-everyone", async || -> laravel::Result<&'static str> {
                    stream::refresh()
                        .broadcast_to("dashboard")
                        .request_id(None::<String>)
                        .await?;
                    Ok("ok")
                });
                route.post("/others", async || -> laravel::Result<&'static str> {
                    stream::remove("x").broadcast_to("dashboard").to_others().await?;
                    Ok("ok")
                });
            });
        })
        .create()
}

fn messages(fake: &broadcast::BroadcastFake) -> Vec<(Vec<String>, String)> {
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
async fn streams_broadcast_to_a_models_private_channel(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;

    stream::append("comments", "Hi").broadcast_to(&post).await?;

    assert_eq!(
        messages(&fake),
        [(
            vec![format!("private-posts.{}", post.id)],
            r#"<turbo-stream action="append" target="comments"><template>Hi</template></turbo-stream>"#.to_owned()
        )]
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn channels_can_be_public_presence_named_or_several(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let id = post.id;

    stream::remove("a").broadcast_to(channel::public(&post)).await?;
    stream::remove("b").broadcast_to(channel::presence(&post)).await?;
    stream::remove("c").broadcast_to("dashboard").await?;
    stream::remove("d").broadcast_to(["one", "two"]).await?;

    let channels: Vec<Vec<String>> = messages(&fake).into_iter().map(|(channels, _)| channels).collect();
    assert_eq!(
        channels,
        [
            vec![format!("posts.{id}")],
            vec![format!("presence-posts.{id}")],
            vec!["private-dashboard".to_owned()],
            vec!["private-one".to_owned()],
            vec!["private-two".to_owned()],
        ]
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn channels_use_the_route_key(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();
    let article = create!(Article {
        title: "Hello",
        slug: "hello-world"
    })
    .await?;

    stream::remove("a").broadcast_to(&article).await?;

    assert_eq!(messages(&fake)[0].0, ["private-posts.hello-world"]);
    Ok(())
}

#[laravel::test(app = app)]
async fn refreshes_carry_the_turbo_request_id(app: Application) {
    let fake = broadcast::fake();

    app.post("/refresh")
        .header("x-turbo-request-id", "abc")
        .await
        .assert_ok();
    app.post("/refresh").await.assert_ok();
    app.post("/refresh-everyone")
        .header("x-turbo-request-id", "abc")
        .await
        .assert_ok();

    let bodies: Vec<String> = messages(&fake).into_iter().map(|(_, message)| message).collect();
    assert_eq!(
        bodies,
        [
            r#"<turbo-stream action="refresh" request-id="abc"></turbo-stream>"#,
            r#"<turbo-stream action="refresh"></turbo-stream>"#,
            r#"<turbo-stream action="refresh"></turbo-stream>"#,
        ]
    );
}

#[laravel::test(app = app)]
async fn broadcasts_can_skip_the_sender(app: Application) {
    let fake = broadcast::fake();

    app.post("/others").header("x-socket-id", "123.456").await.assert_ok();

    let sent = fake.broadcast_named(EVENT_NAME);
    assert_eq!(sent[0].socket.as_deref(), Some("123.456"));
}

#[laravel::test(app = app)]
async fn pending_broadcasts_can_be_configured(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();

    stream::append("comments", "Hi")
        .broadcast_to("dashboard")
        .to(channel::presence("room.1"))
        .action("prepend")
        .target("messages")
        .content(laravel::view::Html::raw("<p>Hey</p>"))
        .attr("data-kind", "chat")
        .await?;
    stream::update("a", "x")
        .broadcast_to("dashboard")
        .targets(".count")
        .morph()
        .await?;
    stream::refresh().broadcast_to("dashboard").preserve_scroll().await?;

    assert_eq!(
        messages(&fake),
        [
            (
                vec!["presence-room.1".to_owned()],
                r#"<turbo-stream action="prepend" target="messages" data-kind="chat"><template><p>Hey</p></template></turbo-stream>"#.to_owned()
            ),
            (
                vec!["private-dashboard".to_owned()],
                r#"<turbo-stream action="update" targets=".count" method="morph"><template>x</template></turbo-stream>"#.to_owned()
            ),
            (
                vec!["private-dashboard".to_owned()],
                r#"<turbo-stream action="refresh" scroll="preserve"></turbo-stream>"#.to_owned()
            ),
        ]
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn cancelled_broadcasts_arent_sent(_app: Application) -> laravel::Result<()> {
    let fake = broadcast::fake();

    stream::remove("a").broadcast_to("dashboard").cancel().await?;
    stream::remove("b").broadcast_to("dashboard").cancel_if(true).await?;
    stream::remove("c").broadcast_to("dashboard").cancel_if(false).await?;

    let bodies: Vec<String> = messages(&fake).into_iter().map(|(_, message)| message).collect();
    assert_eq!(bodies, [r#"<turbo-stream action="remove" target="c"></turbo-stream>"#]);
    Ok(())
}
