mod common;

use laravel::testing::prelude::*;
use turbo::TurboConfig;

#[laravel::test(app = common::create)]
async fn the_config_section_has_defaults(app: Application) {
    let config = app.config().section::<TurboConfig>();

    assert!(config.native_routes);
    assert!(config.frame_redirects);
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = common::configure()
        .with_envs([("TURBO_NATIVE_ROUTES", "false"), ("TURBO_FRAME_REDIRECTS", "false")])
        .create();
    let config = app.config().section::<TurboConfig>();

    assert!(!config.native_routes);
    assert!(!config.frame_redirects);
}
