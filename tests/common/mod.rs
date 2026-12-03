#[allow(dead_code)]
pub mod project;

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(turbo::TurboServiceProvider);
        })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
