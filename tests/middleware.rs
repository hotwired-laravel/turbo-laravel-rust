mod common;

use laravel::http::{Redirect, Request};
use laravel::testing::prelude::*;
use laravel::validation::Valid;
use turbo::RequestExt;

const TURBO_STREAM: &str = "text/vnd.turbo-stream.html, text/html, application/xhtml+xml";

#[laravel::input]
#[validate(anyone)]
pub struct PostForm {
    #[validate(required)]
    title: String,
}

pub mod posts {
    use super::*;

    pub async fn create() -> &'static str {
        "create form"
    }

    pub async fn store(Valid(form): Valid<PostForm>) -> Redirect {
        Redirect::to(format!("/posts/{}", form.title))
    }

    pub async fn edit() -> &'static str {
        "edit form"
    }

    pub async fn update(Valid(_form): Valid<PostForm>) -> Redirect {
        Redirect::to("/posts/1")
    }

    pub async fn publish(Valid(_form): Valid<PostForm>) -> Redirect {
        Redirect::to("/posts/1")
    }

    pub async fn review() -> &'static str {
        "review form"
    }
}

fn routes(builder: laravel::foundation::ApplicationBuilder) -> laravel::foundation::ApplicationBuilder {
    builder.with_routing(|routing, _| {
        routing.web(|route| {
            route.get("/posts/create", posts::create);
            route.post("/posts", posts::store);
            route.get("/posts/{post}/edit", posts::edit);
            route.put("/posts/{post}", posts::update);
            route.post("/posts/{post}/publish", posts::publish);
            route.get("/posts/{post}/review", posts::review);
            route.get("/request", async |request: Request| {
                format!(
                    "stream={} frame={:?} from_comments={} id={:?}",
                    request.wants_turbo_stream(),
                    request.turbo_frame(),
                    request.was_from_turbo_frame("comments"),
                    request.turbo_request_id(),
                )
            });
            route.get("/context", async || {
                format!("{:?}", laravel::context::get_hidden::<String>("turbo.request_id"))
            });
        });
    })
}

fn app() -> Application {
    routes(common::configure()).create()
}

#[laravel::test(app = app)]
async fn the_request_reads_turbo_headers(app: Application) {
    app.get("/request")
        .header("accept", TURBO_STREAM)
        .header("turbo-frame", "comments")
        .header("x-turbo-request-id", "abc")
        .await
        .assert_see(r#"stream=true frame=Some("comments") from_comments=true id=Some("abc")"#);

    app.get("/request")
        .header("accept", "text/html")
        .await
        .assert_see("stream=false frame=None from_comments=false id=None");
}

#[laravel::test(app = app)]
async fn redirects_after_turbo_form_submissions_become_303(app: Application) {
    app.post("/posts")
        .header("accept", TURBO_STREAM)
        .form([("title", "hello")])
        .await
        .assert_status(303)
        .assert_header("location", "/posts/hello");
}

#[laravel::test(app = app)]
async fn other_redirects_keep_their_status(app: Application) {
    app.post("/posts").form([("title", "hello")]).await.assert_status(302);
}

#[laravel::test(app = app)]
async fn failed_validation_in_a_frame_redirects_to_the_create_form(app: Application) {
    app.post("/posts")
        .header("accept", TURBO_STREAM)
        .header("turbo-frame", "new_post")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_status(303)
        .assert_header("location", "http://localhost/posts/create")
        .assert_invalid(&["title"]);
}

#[laravel::test(app = app)]
async fn failed_validation_in_a_frame_redirects_to_the_edit_form(app: Application) {
    app.put("/posts/42")
        .header("turbo-frame", "post_42")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/posts/42/edit");
}

#[laravel::test(app = app)]
async fn failed_validation_outside_a_frame_redirects_back(app: Application) {
    app.post("/posts")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_redirect_to("http://localhost/dashboard");
}

#[laravel::test(app = app)]
async fn successful_frame_submissions_keep_their_redirect(app: Application) {
    app.post("/posts")
        .header("turbo-frame", "new_post")
        .form([("title", "hello")])
        .await
        .assert_header("location", "/posts/hello");
}

#[laravel::test(app = app)]
async fn actions_outside_the_convention_redirect_back(app: Application) {
    app.post("/posts/42/publish")
        .header("turbo-frame", "post_42")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_redirect_to("http://localhost/dashboard");
}

#[laravel::test]
async fn explicit_mappings_redirect_other_actions() {
    let app = routes(common::configure())
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.remove::<turbo::Middleware>()
                    .prepend(turbo::Middleware::new().redirect_frame_failures(posts::publish, posts::review));
            });
        })
        .create();

    app.post("/posts/42/publish")
        .header("turbo-frame", "post_42")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_redirect_to("http://localhost/posts/42/review");
}

#[laravel::test]
async fn frame_redirects_can_be_turned_off() {
    let app = routes(common::configure())
        .with_envs([("TURBO_FRAME_REDIRECTS", "false")])
        .create();

    app.post("/posts")
        .header("turbo-frame", "new_post")
        .header("referer", "http://localhost/dashboard")
        .form([("title", "")])
        .await
        .assert_redirect_to("http://localhost/dashboard");
}

#[laravel::test(app = app)]
async fn the_request_id_is_kept_in_the_context(app: Application) {
    app.get("/context")
        .header("x-turbo-request-id", "abc-123")
        .await
        .assert_see(r#"Some("abc-123")"#);

    app.get("/context").await.assert_see("None");
}
