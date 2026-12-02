mod common;

use laravel::http::{Redirect, Request};
use laravel::testing::prelude::*;
use laravel::view::view;
use turbo::{Native, RequestExt};

const NATIVE_AGENT: &str = "Mozilla/5.0 (iPhone) Hotwire Native iOS; Turbo Native iOS;";

fn routes(builder: laravel::foundation::ApplicationBuilder) -> laravel::foundation::ApplicationBuilder {
    builder
        .with_views(|views, _| {
            views.namespace("fixtures", laravel::embed!("tests/views"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/recede", async |native: Native| {
                    native
                        .recede_or(Redirect::to("/posts?page=2#top"))
                        .with("status", "Saved")
                });
                route.post("/resume", async |native: Native| {
                    native.resume_or(Redirect::to("/posts"))
                });
                route.post("/refresh", async |native: Native| {
                    native.refresh_or(Redirect::to("/posts"))
                });
                route.get("/is-native", async |request: Request| {
                    format!("{}", request.is_native())
                });
                route.get("/template", async || view("fixtures::native", ()));
            });
        })
}

fn app() -> Application {
    routes(common::configure()).create()
}

#[laravel::test(app = app)]
async fn browsers_follow_the_given_redirect(app: Application) {
    app.post("/recede")
        .await
        .assert_redirect_to("/posts?page=2#top")
        .assert_session_has("status", "Saved");
    app.post("/resume").await.assert_redirect_to("/posts");
    app.post("/refresh").await.assert_redirect_to("/posts");
}

#[laravel::test(app = app)]
async fn native_apps_go_to_the_historical_location_routes(app: Application) {
    app.post("/recede")
        .header("user-agent", NATIVE_AGENT)
        .await
        .assert_redirect_to("/recede_historical_location?page=2")
        .assert_session_has("status", "Saved");
    app.post("/resume")
        .header("user-agent", NATIVE_AGENT)
        .await
        .assert_redirect_to("/resume_historical_location");
    app.post("/refresh")
        .header("user-agent", "Turbo Native Android")
        .await
        .assert_redirect_to("/refresh_historical_location");
}

#[laravel::test(app = app)]
async fn the_historical_location_routes_respond(app: Application) {
    app.get("/recede_historical_location")
        .await
        .assert_ok()
        .assert_see("Going back...");
    app.get("/resume_historical_location")
        .await
        .assert_ok()
        .assert_see("Staying put...");
    app.get("/refresh_historical_location")
        .await
        .assert_ok()
        .assert_see("Refreshing...");
}

#[laravel::test]
async fn the_routes_can_be_turned_off() {
    let app = routes(common::configure())
        .with_envs([("TURBO_NATIVE_ROUTES", "false")])
        .create();

    app.get("/recede_historical_location").await.assert_not_found();
}

#[laravel::test(app = app)]
async fn requests_and_templates_detect_native_apps(app: Application) {
    app.get("/is-native")
        .header("user-agent", NATIVE_AGENT)
        .await
        .assert_see("true");
    app.get("/is-native")
        .header("user-agent", "Mozilla/5.0")
        .await
        .assert_see("false");

    app.get("/template")
        .header("user-agent", NATIVE_AGENT)
        .await
        .assert_see("native");
    app.get("/template").await.assert_see("browser");
}
