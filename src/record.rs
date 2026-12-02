//! Record identifiers: the `id` and `class` that a model's elements carry on the page, so a stream
//! can find them again.
//!
//! [`DomId`] works for every [`#[model]`](laravel::model::model) in Rust. To use `dom_id` and
//! `dom_class` in templates, mark the model with
//! [`#[turbo::record_identifier]`](crate::record_identifier).

use laravel::model::Model;
use laravel::view::minijinja::value::{Value, ValueKind};
use laravel::view::minijinja::{Error, ErrorKind};

/// The serialized field that names a model's type in templates. `$` keeps templates from reading
/// it by accident, since it can't start a Jinja identifier.
pub const MODEL_TAG: &str = "$model";

/// The `id` and `class` of a model's elements, from the model's morph name (`post` for `Post`)
/// and key.
///
/// Every [`#[model]`](laravel::model::model) implements it.
///
/// ```no_run
/// # use laravel::model::model;
/// # #[model] pub struct Comment { pub id: i64 }
/// # fn example(comment: Comment) {
/// use turbo::DomId;
///
/// comment.dom_id();                  // "comment_7"
/// comment.dom_id_with("edit");       // "edit_comment_7"
/// Comment::new_dom_id();             // "new_comment"
/// Comment::dom_class();              // "comment"
/// Comment::dom_class_with("card");   // "card_comment"
/// # }
/// ```
pub trait DomId {
    /// The element id: the morph name and the key, as in `comment_7`.
    fn dom_id(&self) -> String;

    /// The element id with a prefix, as in `edit_comment_7`.
    fn dom_id_with(&self, prefix: &str) -> String {
        format!("{prefix}_{}", self.dom_id())
    }

    /// The element id for a record that doesn't exist yet, as in `new_comment`.
    fn new_dom_id() -> String
    where
        Self: Sized,
    {
        format!("new_{}", Self::dom_class())
    }

    /// The element class: the morph name, as in `comment`.
    fn dom_class() -> String
    where
        Self: Sized;

    /// The element class with a prefix, as in `card_comment`.
    fn dom_class_with(prefix: &str) -> String
    where
        Self: Sized,
    {
        format!("{prefix}_{}", Self::dom_class())
    }
}

impl<M: Model> DomId for M {
    fn dom_id(&self) -> String {
        format!("{}_{}", M::META.morph, M::META.key.get(self))
    }

    fn dom_class() -> String {
        M::META.morph.to_owned()
    }
}

/// The element id of a model, as in `comment_7`. The same as [`DomId::dom_id`].
pub fn dom_id(model: &impl DomId) -> String {
    model.dom_id()
}

/// A model that `#[turbo::record_identifier]` registered, so templates can identify it by the
/// name its `$model` field holds.
#[doc(hidden)]
pub struct __Record {
    name: &'static str,
    meta: fn() -> RecordMeta,
}

/// What templates need to know about a registered model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordMeta {
    pub(crate) morph: &'static str,
    pub(crate) table: &'static str,
    pub(crate) key: &'static str,
    pub(crate) route_key: &'static str,
}

impl __Record {
    /// Registers the model `M` under its struct name.
    #[must_use]
    pub const fn new<M: Model>(name: &'static str) -> Self {
        Self { name, meta: meta::<M> }
    }
}

fn meta<M: Model>() -> RecordMeta {
    RecordMeta {
        morph: M::META.morph,
        table: M::META.table,
        key: M::META.key.name(),
        route_key: M::META.route_key,
    }
}

laravel::__inventory::collect!(__Record);

/// The registered model with this struct name.
pub(crate) fn find(name: &str) -> Option<RecordMeta> {
    laravel::__inventory::iter::<__Record>
        .into_iter()
        .find(|record| record.name == name)
        .map(|record| (record.meta)())
}

/// A model in a template: its metadata, and the value of a field by name.
pub(crate) struct TemplateRecord {
    pub(crate) meta: RecordMeta,
    value: Value,
}

impl TemplateRecord {
    /// The model a template value holds, from its `$model` field.
    pub(crate) fn of(value: &Value) -> Result<Self, Error> {
        if value.kind() != ValueKind::Map {
            return Err(not_a_model(value));
        }
        let name = value
            .get_attr(MODEL_TAG)
            .ok()
            .filter(|name| !name.is_undefined() && !name.is_none())
            .ok_or_else(|| not_a_model(value))?;
        let name = name.as_str().ok_or_else(|| not_a_model(value))?;
        let meta = find(name).ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidOperation,
                format!("`{name}` isn't registered: mark the model with `#[turbo::record_identifier]`"),
            )
        })?;

        Ok(Self {
            meta,
            value: value.clone(),
        })
    }

    /// The value of a field, as text, or `None` when it's missing.
    pub(crate) fn field(&self, name: &str) -> Option<String> {
        key_text(&self.value.get_attr(name).ok()?)
    }

    /// The model's key, as text.
    pub(crate) fn key(&self) -> Option<String> {
        self.field(self.meta.key)
    }
}

fn not_a_model(value: &Value) -> Error {
    Error::new(
        ErrorKind::InvalidOperation,
        format!(
            "expected a model marked with `#[turbo::record_identifier]`, not {}: \
             for other values, name the type as in `dom_id(\"post\", post)`",
            value.kind()
        ),
    )
}

/// A key or field as text: a string or number, or `None` for a missing value.
fn key_text(value: &Value) -> Option<String> {
    match value.kind() {
        ValueKind::String => value.as_str().map(str::to_owned),
        ValueKind::Number => Some(value.to_string()),
        _ => None,
    }
}

/// The key of a value given to the two-argument `dom_id("post", value)`: a map's `id`, a string or
/// number, or `None` for a record that doesn't exist yet.
fn plain_key(value: &Value) -> Result<Option<String>, Error> {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Ok(None),
        ValueKind::Map => Ok(value.get_attr("id").ok().as_ref().and_then(key_text)),
        ValueKind::String | ValueKind::Number => Ok(key_text(value)),
        kind => Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("`dom_id` expects a key, a map with an `id`, or `none`, not {kind}"),
        )),
    }
}

fn join(prefix: Option<&str>, rest: &str) -> String {
    match prefix {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}_{rest}"),
        _ => rest.to_owned(),
    }
}

/// `dom_id(post)`, `dom_id(post, "comments")`, `dom_id("post", post)` and `dom_id("post", none)`.
pub(crate) fn template_dom_id(subject: Value, second: Option<Value>) -> Result<String, Error> {
    if let Some(morph) = subject.as_str() {
        let key = plain_key(&second.unwrap_or(Value::UNDEFINED))?;
        return Ok(match key {
            Some(key) => format!("{morph}_{key}"),
            None => format!("new_{morph}"),
        });
    }

    let record = TemplateRecord::of(&subject)?;
    let prefix = second.as_ref().and_then(Value::as_str);
    Ok(match record.key() {
        Some(key) => join(prefix, &format!("{}_{key}", record.meta.morph)),
        None => join(prefix, &format!("new_{}", record.meta.morph)),
    })
}

/// `dom_class(post)`, `dom_class(post, "card")` and `dom_class("post", "card")`.
pub(crate) fn template_dom_class(subject: Value, prefix: Option<String>) -> Result<String, Error> {
    let morph = match subject.as_str() {
        Some(morph) => morph.to_owned(),
        None => TemplateRecord::of(&subject)?.meta.morph.to_owned(),
    };
    Ok(join(prefix.as_deref(), &morph))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_string_form_names_the_type() {
        assert_eq!(
            template_dom_id(Value::from("post"), Some(Value::from(42))).unwrap(),
            "post_42"
        );
        assert_eq!(
            template_dom_id(Value::from("post"), Some(Value::from("abc"))).unwrap(),
            "post_abc"
        );
        assert_eq!(
            template_dom_id(Value::from("post"), Some(Value::from(()))).unwrap(),
            "new_post"
        );
        assert_eq!(template_dom_id(Value::from("post"), None).unwrap(), "new_post");

        let map = Value::from_iter([("id", Value::from(7))]);
        assert_eq!(template_dom_id(Value::from("comment"), Some(map)).unwrap(), "comment_7");
    }

    #[test]
    fn plain_maps_are_not_models() {
        let map = Value::from_iter([("id", Value::from(7))]);
        let error = template_dom_id(map, None).unwrap_err().to_string();

        assert!(error.contains("#[turbo::record_identifier]"), "{error}");
        assert!(error.contains(r#"dom_id("post", post)"#), "{error}");
    }

    #[test]
    fn unregistered_models_say_how_to_register() {
        let map = Value::from_iter([(MODEL_TAG, Value::from("Ghost")), ("id", Value::from(1))]);
        let error = template_dom_id(map, None).unwrap_err().to_string();

        assert!(error.contains("`Ghost` isn't registered"), "{error}");
    }

    #[test]
    fn classes_take_an_optional_prefix() {
        assert_eq!(template_dom_class(Value::from("post"), None).unwrap(), "post");
        assert_eq!(
            template_dom_class(Value::from("post"), Some("card".into())).unwrap(),
            "card_post"
        );
    }
}
