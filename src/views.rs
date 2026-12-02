use laravel::view::minijinja::Environment;

use crate::record::{template_dom_class, template_dom_id};

/// Registers Turbo's template functions.
pub(crate) fn register(environment: &mut Environment<'static>) {
    environment.add_function("dom_id", template_dom_id);
    environment.add_function("dom_class", template_dom_class);
}
