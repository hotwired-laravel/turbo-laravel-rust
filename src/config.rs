use laravel::config::Section;

/// The `turbo` configuration section.
///
/// Every field can be set through its environment variable, or changed in an application's
/// `with_config` callback with `config.section_mut::<TurboConfig>()`.
#[derive(Debug, Clone, Section)]
pub struct TurboConfig {
    /// Whether to register the Hotwire Native historical location routes:
    /// `/recede_historical_location`, `/resume_historical_location` and
    /// `/refresh_historical_location`.
    #[env("TURBO_NATIVE_ROUTES", default = true)]
    pub native_routes: bool,

    /// Whether failed validation redirects from Turbo Frame requests go to the matching form
    /// route, such as `posts::create` for `posts::store`, instead of back to the page.
    #[env("TURBO_FRAME_REDIRECTS", default = true)]
    pub frame_redirects: bool,
}
