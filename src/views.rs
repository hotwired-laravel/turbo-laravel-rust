use laravel::view::Attributes;
use laravel::view::minijinja::value::{Kwargs, Value};
use laravel::view::minijinja::{Environment, Error, ErrorKind, State};

use crate::record::{TemplateRecord, template_dom_class, template_dom_id};

/// Registers Turbo's template functions.
pub(crate) fn register(environment: &mut Environment<'static>) {
    environment.add_function("dom_id", template_dom_id);
    environment.add_function("dom_class", template_dom_class);
    environment.add_function("turbo_stream_from", turbo_stream_from);
    environment.add_function("turbo_refreshes_with", turbo_refreshes_with);
    environment.add_function("turbo_exempts_page_from_cache", || {
        markup(r#"<meta name="turbo-cache-control" content="no-cache">"#)
    });
    environment.add_function("turbo_exempts_page_from_preview", || {
        markup(r#"<meta name="turbo-cache-control" content="no-preview">"#)
    });
    environment.add_function("turbo_page_requires_reload", || {
        markup(r#"<meta name="turbo-visit-control" content="reload">"#)
    });
    environment.add_function("is_native", |state: &State| {
        state
            .lookup(crate::middleware::NATIVE)
            .is_some_and(|native| native.is_true())
    });
    environment.add_function("turbo_page_view_transition", || {
        markup(r#"<meta name="view-transition" content="same-origin">"#)
    });
}

fn markup(html: &str) -> Value {
    Value::from_safe_string(html.to_owned())
}

/// The channel a page subscribes to: a model's `{table}.{route key}`, or a name as it is.
pub(crate) fn channel_name(source: &Value) -> Result<String, Error> {
    if let Some(name) = source.as_str() {
        return Ok(name.to_owned());
    }

    let record = TemplateRecord::of(source)?;
    let key = record
        .field(record.meta.route_key)
        .or_else(|| record.key())
        .ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidOperation,
                format!("the model has no `{}` to name its channel", record.meta.route_key),
            )
        })?;

    Ok(format!("{}.{key}", record.meta.table))
}

/// `turbo_stream_from(post)`, `turbo_stream_from(post, type="public")` and
/// `turbo_stream_from("dashboard")`: subscribes the page to a channel's broadcasts.
fn turbo_stream_from(source: Value, kwargs: Kwargs) -> Result<Value, Error> {
    let kind: Option<String> = kwargs.get("type")?;
    kwargs.assert_all_used()?;

    let kind = kind.unwrap_or_else(|| "private".to_owned());
    if !matches!(kind.as_str(), "private" | "public" | "presence") {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("a channel's type is `private`, `public` or `presence`, not `{kind}`"),
        ));
    }

    let mut attributes = Attributes::new();
    attributes
        .insert("channel", channel_name(&source)?)
        .expect("a valid attribute name");
    attributes.insert("type", kind).expect("a valid attribute name");

    Ok(markup(&format!(
        "<turbo-echo-stream-source {attributes}></turbo-echo-stream-source>"
    )))
}

/// `turbo_refreshes_with(method="morph", scroll="preserve")`: how Turbo refreshes the page.
fn turbo_refreshes_with(kwargs: Kwargs) -> Result<Value, Error> {
    let method: Option<String> = kwargs.get("method")?;
    let scroll: Option<String> = kwargs.get("scroll")?;
    kwargs.assert_all_used()?;

    let method = method.unwrap_or_else(|| "replace".to_owned());
    let scroll = scroll.unwrap_or_else(|| "reset".to_owned());
    if !matches!(method.as_str(), "replace" | "morph") {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("the refresh method is `replace` or `morph`, not `{method}`"),
        ));
    }
    if !matches!(scroll.as_str(), "reset" | "preserve") {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("the refresh scroll is `reset` or `preserve`, not `{scroll}`"),
        ));
    }

    Ok(markup(&format!(
        r#"<meta name="turbo-refresh-method" content="{method}"><meta name="turbo-refresh-scroll" content="{scroll}">"#
    )))
}
