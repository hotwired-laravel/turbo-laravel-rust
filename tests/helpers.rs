mod common;

use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::view::{data, view};

#[turbo::record_identifier]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub slug: String,
}

fn app() -> Application {
    common::configure()
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .refresh_database()
        .with_views(|views, _| {
            views.namespace("fixtures", laravel::embed!("tests/views"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/posts/{post}", async |post: Post| {
                    view("fixtures::posts.helpers", data! { post })
                });
                route.get("/bad-refresh", async || view("fixtures::posts.bad_refresh", ()));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn the_helpers_render_turbo_tags(app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let id = post.id;

    app.get(format!("/posts/{id}"))
        .await
        .assert_ok()
        .assert_see(&format!(
            r#"A<turbo-echo-stream-source channel="posts.{id}" type="private"></turbo-echo-stream-source>"#
        ))
        .assert_see(&format!(
            r#"B<turbo-echo-stream-source channel="posts.{id}" type="public"></turbo-echo-stream-source>"#
        ))
        .assert_see(r#"C<turbo-echo-stream-source channel="dashboard" type="private"></turbo-echo-stream-source>"#)
        .assert_see(r#"D<meta name="turbo-refresh-method" content="morph"><meta name="turbo-refresh-scroll" content="preserve">"#)
        .assert_see(r#"E<meta name="turbo-refresh-method" content="replace"><meta name="turbo-refresh-scroll" content="reset">"#)
        .assert_see(concat!(
            r#"F<meta name="turbo-cache-control" content="no-cache">"#,
            r#"<meta name="turbo-cache-control" content="no-preview">"#,
            r#"<meta name="turbo-visit-control" content="reload">"#,
            r#"<meta name="view-transition" content="same-origin">"#,
        ))
        .assert_see(&format!(r#"id="comments_post_{id}""#))
        .assert_see(r#"src="/posts/1/comments""#)
        .assert_see(r#"loading="lazy""#)
        .assert_see(r#">Loading…</turbo-frame>"#)
        .assert_see(r#"H<turbo-frame id="modal"></turbo-frame>"#)
        .assert_see(&format!(r#"I<turbo-frame id="post_{id}">x</turbo-frame>"#));

    Ok(())
}

#[laravel::test(app = app)]
async fn invalid_refresh_options_are_template_errors(app: Application) {
    app.get("/bad-refresh").await.assert_status(500);
}
