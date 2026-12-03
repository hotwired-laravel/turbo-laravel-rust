use laravel::config::app::Environment;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::TurboConfig;
use crate::install::Install;
use crate::middleware::{CaptureSession, Middleware};
use crate::skills::Skills;

/// Registers Turbo with a Laravel application.
///
/// ```no_run
/// use laravel::Application;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(turbo::TurboServiceProvider);
///     });
/// ```
pub struct TurboServiceProvider;

impl ServiceProvider for TurboServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let middleware = if app.config().section::<TurboConfig>().frame_redirects {
            Middleware::new()
        } else {
            Middleware::new().without_frame_redirects()
        };

        // `Middleware` runs before the session starts, so it sees the errors that a failed
        // validation flashes. `CaptureSession` hands it the session from inside the group...
        app.middleware().web(|web| {
            web.prepend(middleware).append(CaptureSession);
        });

        if app.config().section::<TurboConfig>().native_routes {
            app.routing().web(|route| {
                route.get(crate::native::RECEDE_PATH, crate::native::recede);
                route.get(crate::native::RESUME_PATH, crate::native::resume);
                route.get(crate::native::REFRESH_PATH, crate::native::refresh);
            });
        }

        // `turbo:install` and `turbo:skills` change the application's files, so they're only for
        // development.
        if matches!(app.config().app.env, Environment::Local | Environment::Testing) {
            app.commands().add::<Install>().add::<Skills>();
        }

        app.views()
            .namespace("turbo", laravel::embed!("resources/views"))
            .minijinja(crate::views::register);
    }
}
