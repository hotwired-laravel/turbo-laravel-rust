mod common;

use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::view::{data, view};
use turbo::{DomId, stream};

#[turbo::record_identifier]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub slug: String,
}

/// A model whose morph and table differ from its struct name.
#[turbo::record_identifier]
#[model(table = "people", morph = "member")]
pub struct Person {
    pub id: i64,
    pub name: String,
}

async fn show(post: Post) -> laravel::Result<laravel::view::View> {
    let person = create!(Person { name: "Taylor" }).await?;

    Ok(view("fixtures::posts.show", data! { post, person }))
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
                route.get("/posts/{post}", show);
                route.get("/plain", async || {
                    view(
                        "fixtures::posts.plain",
                        data! { post => serde_json::json!({ "id": 1 }) },
                    )
                });
                route.get("/posts/{post}/stream", async |post: Post| stream::replace(&post, "x"));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn models_have_dom_ids_and_classes(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let person = create!(Person { name: "Taylor" }).await?;

    assert_eq!(post.dom_id(), format!("post_{}", post.id));
    assert_eq!(post.dom_id_with("comments"), format!("comments_post_{}", post.id));
    assert_eq!(turbo::dom_id(&post), post.dom_id());
    assert_eq!(Post::new_dom_id(), "new_post");
    assert_eq!(Post::dom_class(), "post");
    assert_eq!(Post::dom_class_with("card"), "card_post");
    assert_eq!(person.dom_id(), format!("member_{}", person.id));

    Ok(())
}

#[laravel::test(app = app)]
async fn templates_identify_marked_models(app: Application) -> laravel::Result<()> {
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
            r#"<article id="post_{id}" class="post card_post">Hello</article>"#
        ))
        .assert_see(&format!(r#"<div id="comments_post_{id}">"#))
        .assert_see(r#"class="member""#)
        .assert_see(&format!(r#"<i id="post_{id}"></i><i id="new_post"></i>"#));

    Ok(())
}

#[laravel::test(app = app)]
async fn plain_maps_are_a_template_error(app: Application) {
    app.get("/plain").await.assert_status(500);
}

#[laravel::test(app = app)]
async fn models_are_stream_targets(app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;

    app.get(format!("/posts/{}/stream", post.id))
        .await
        .assert_see(&format!(r#"<turbo-stream action="replace" target="post_{}">"#, post.id));

    Ok(())
}

#[laravel::test(app = app)]
async fn the_tag_names_the_type_in_json(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello",
        slug: "hello"
    })
    .await?;
    let json = serde_json::to_value(&post).expect("the post serializes");

    assert_eq!(json["$model"], "Post");
    assert_eq!(json["title"], "Hello");

    Ok(())
}
