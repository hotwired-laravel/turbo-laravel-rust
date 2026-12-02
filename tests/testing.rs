mod common;

use laravel::broadcast;
use laravel::http::{IntoResponse, Redirect, Request};
use laravel::testing::prelude::*;
use turbo::testing::prelude::*;
use turbo::{Native, RequestExt, stream};

fn app() -> Application {
    common::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/comments", async |request: Request| {
                    if request.wants_turbo_stream() {
                        return turbo::streams([
                            stream::append("comments", "Hi there"),
                            stream::update("comments_count", "2"),
                        ])
                        .into_response();
                    }
                    Redirect::to("/comments").into_response()
                });
                route.get("/frame", async |request: Request| {
                    format!("{:?}", request.turbo_frame())
                });
                route.post("/native", async |native: Native| {
                    native.recede_or(Redirect::to("/posts"))
                });
                route.post("/resume", async |native: Native| {
                    native.resume_or(Redirect::to("/posts"))
                });
                route.post("/refresh", async |native: Native| {
                    native.refresh_or(Redirect::to("/posts"))
                });
                route.post("/broadcast", async || -> laravel::Result<&'static str> {
                    stream::remove("comment_1").broadcast_to("posts.1").await?;
                    stream::append("comments", "Hello").broadcast_to("posts.1").await?;
                    Ok("ok")
                });
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn turbo_requests_get_stream_responses(app: Application) {
    app.post("/comments")
        .turbo()
        .await
        .assert_turbo_stream()
        .count(2)
        .has(|s| s.action("append").target("comments").see("Hi"))
        .has(|s| s.action("update").target("comments_count"))
        .missing(|s| s.action("remove"));

    app.post("/comments").await.assert_not_turbo_stream();
}

#[laravel::test(app = app)]
async fn requests_can_come_from_a_frame(app: Application) {
    app.get("/frame")
        .from_turbo_frame("comments")
        .await
        .assert_see(r#"Some("comments")"#);
}

#[laravel::test(app = app)]
async fn native_requests_get_native_redirects(app: Application) {
    app.post("/native").native().await.assert_redirect_recede();
    app.post("/resume").native().await.assert_redirect_resume();
    app.post("/refresh").native().await.assert_redirect_refresh();
}

#[laravel::test(app = app)]
async fn broadcasts_can_be_asserted(app: Application) {
    let fake = broadcast::fake();
    fake.assert_no_turbo_stream_broadcasted();

    app.post("/broadcast").await.assert_ok();

    fake.assert_turbo_stream_broadcasted(|s| s.action("remove").target("comment_1").channel("private-posts.1"))
        .assert_turbo_stream_broadcasted(|s| s.action("append").see("Hello"))
        .assert_turbo_stream_broadcasted_times(2, |s| s.channel("private-posts.1"));
}

#[laravel::test(app = app)]
#[should_panic(expected = r#"expected a stream with action="prepend", but none matched among:"#)]
async fn a_missing_stream_explains_what_it_found(app: Application) {
    let _ = app
        .post("/comments")
        .turbo()
        .await
        .assert_turbo_stream()
        .has(|s| s.action("prepend"));
}

#[laravel::test(app = app)]
#[should_panic(expected = "expected a Turbo Stream response")]
async fn a_html_response_isnt_a_stream(app: Application) {
    app.post("/comments").await.assert_turbo_stream();
}

#[laravel::test(app = app)]
#[should_panic(expected = "expected a redirect to `/recede_historical_location`")]
async fn a_browser_redirect_isnt_a_recede(app: Application) {
    app.post("/native").await.assert_redirect_recede();
}
