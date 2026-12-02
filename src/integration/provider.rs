use ::laravel::config::{Config, Env};
use ::laravel::foundation::ServiceProvider;

/// Registers the `slug` config section so [`SlugSettings::from_config`](crate::SlugSettings::from_config) reads
/// `SLUG_*` variables.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_slug::SlugServiceProvider);
/// })
/// ```
///
/// The provider is optional: without it every model uses the built-in defaults.
#[derive(Debug, Clone, Copy, Default)]
pub struct SlugServiceProvider;

impl ServiceProvider for SlugServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }
}
