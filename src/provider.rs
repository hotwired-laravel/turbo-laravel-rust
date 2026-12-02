use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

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
}
