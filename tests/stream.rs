mod common;

use laravel::http::IntoResponse;
use laravel::testing::prelude::*;
use laravel::view::{data, view};
use turbo::stream;

fn app() -> Application {
    common::configure()
        .with_views(|views, _| {
            views.namespace("fixtures", laravel::embed!("tests/views"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/one", async || stream::remove("comment_1"));
                route.get("/many", async || {
                    turbo::streams([
                        stream::append(
                            "comments",
                            view("fixtures::comments.partials.comment", data! { id => 7, body => "<Hi>" }),
                        ),
                        stream::replace(
                            "comment_7",
                            view("fixtures::comments.partials.comment", data! { id => 7, body => "x" })
                                .fragment("footer"),
                        ),
                    ])
                    .into_response()
                });
                route.get("/missing", async || stream::append("x", view("fixtures::missing", ())));
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn a_stream_is_a_turbo_stream_response(app: Application) {
    app.get("/one")
        .await
        .assert_ok()
        .assert_header("content-type", "text/vnd.turbo-stream.html; charset=utf-8")
        .assert_see(r#"<turbo-stream action="remove" target="comment_1"></turbo-stream>"#);
}

#[laravel::test(app = app)]
async fn streams_render_views_and_fragments(app: Application) {
    let response = app.get("/many").await;

    response
        .assert_ok()
        .assert_header("content-type", "text/vnd.turbo-stream.html; charset=utf-8");
    let body = response.text();
    assert!(
        body.starts_with(
            r#"<turbo-stream action="append" target="comments"><template><p id="comment_7">&lt;Hi&gt;</p>"#
        ),
        "{body}"
    );
    assert!(body.contains(r#"<turbo-stream action="replace" target="comment_7"><template><footer>7</footer></template></turbo-stream>"#), "{body}");
}

#[laravel::test(app = app)]
async fn a_view_that_fails_to_render_is_an_error(app: Application) {
    app.get("/missing").await.assert_status(500);
}
