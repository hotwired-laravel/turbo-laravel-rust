//! Turbo Streams: small pieces of HTML that tell Turbo to append, replace or remove elements on
//! the page.
//!
//! Each action has a constructor that returns a [`Stream`], and modifiers such as
//! [`morph`](Stream::morph) chain on the result. A handler returns a stream, or several with
//! [`streams`](crate::streams), as its response:
//!
//! ```no_run
//! use laravel::http::{IntoResponse, Request, Response};
//! use laravel::view::{Html, data, view};
//! use turbo::stream;
//!
//! async fn store(request: Request) -> Response {
//!     turbo::streams([
//!         stream::append("comments", view("comments.partials.comment", data! { body => "Hi" })),
//!         stream::update("comments_count", "3"),
//!         stream::remove("flash"),
//!     ])
//!     .into_response()
//! }
//! ```
//!
//! Every action except `refresh` has an `_all` variant, such as [`remove_all`], that takes a CSS
//! selector and changes every element it matches. [`action`] builds a custom stream action.

use laravel::http::{IntoResponse, Response};
use laravel::view::minijinja::HtmlEscape;
use laravel::view::{Attributes, Html, View};

/// The media type of a Turbo Stream response, which Turbo also sends in `Accept` when it can
/// handle one.
pub const MIME_TYPE: &str = "text/vnd.turbo-stream.html";

/// The `Content-Type` of a Turbo Stream response.
const CONTENT_TYPE: &str = "text/vnd.turbo-stream.html; charset=utf-8";

/// The element, or elements, that a stream changes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selector {
    /// One element, by its id: `target="…"`.
    Id(String),
    /// Every element that matches a CSS selector: `targets="…"`.
    Css(String),
}

/// The id of the element a stream changes.
///
/// It's implemented for strings, so you may pass an element's id as `"comments"`, and for
/// models, whose [`dom_id`](crate::DomId::dom_id) becomes the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target(String);

impl Target {
    /// The element's id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Target {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<String> for Target {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// A model's [`dom_id`](crate::DomId::dom_id), as in `comment_7`.
impl<M: laravel::model::Model> From<&M> for Target {
    fn from(model: &M) -> Self {
        Self(crate::DomId::dom_id(model))
    }
}

/// What a stream puts on the page.
///
/// - A [`View`] renders when the stream does. `view(..).fragment("form")` renders one block.
/// - [`Html`] goes in as it is, without escaping.
/// - A `String` or `&str` is text, so it's HTML-escaped.
#[derive(Debug, Clone)]
pub enum Content {
    /// A view to render.
    View(Box<View>),
    /// Markup to send as it is.
    Html(Html),
    /// Text to escape.
    Text(String),
}

impl Content {
    fn render(&self) -> laravel::Result<String> {
        Ok(match self {
            Self::View(view) => view.render()?.into_string(),
            Self::Html(html) => html.as_str().to_owned(),
            Self::Text(text) => HtmlEscape(text).to_string(),
        })
    }
}

impl From<View> for Content {
    fn from(view: View) -> Self {
        Self::View(Box::new(view))
    }
}

impl From<Html> for Content {
    fn from(html: Html) -> Self {
        Self::Html(html)
    }
}

impl From<String> for Content {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Content {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<&String> for Content {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

/// One `<turbo-stream>` element.
///
/// Build one with an action's constructor, such as [`append`] or [`remove`], then chain
/// modifiers. A stream is a response on its own, and [`streams`](crate::streams) combines several.
#[derive(Debug, Clone)]
#[must_use = "a stream does nothing unless it's returned or broadcast"]
pub struct Stream {
    action: String,
    selector: Option<Selector>,
    attributes: Vec<(String, String)>,
    content: Option<Content>,
}

impl Stream {
    fn new(action: &str) -> Self {
        Self {
            action: action.to_owned(),
            selector: None,
            attributes: Vec::new(),
            content: None,
        }
    }

    /// Changes the stream's action.
    pub(crate) fn with_action(mut self, action: &str) -> Self {
        action.clone_into(&mut self.action);
        self
    }

    fn with_target(mut self, target: impl Into<Target>) -> Self {
        self.selector = Some(Selector::Id(target.into().0));
        self
    }

    fn with_targets(mut self, selector: &str) -> Self {
        self.selector = Some(Selector::Css(selector.to_owned()));
        self
    }

    /// Sets the element the stream changes, replacing any target or targets set before. For a
    /// custom [`action`].
    pub fn target(self, target: impl Into<Target>) -> Self {
        self.with_target(target)
    }

    /// Sets a CSS selector for every element the stream changes, replacing any target or targets
    /// set before. For a custom [`action`].
    pub fn targets(self, selector: &str) -> Self {
        self.with_targets(selector)
    }

    /// Sets what the stream puts on the page. For a custom [`action`].
    pub fn content(mut self, content: impl Into<Content>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Adds an attribute to the `<turbo-stream>` element, replacing one of the same name.
    pub fn attr(mut self, name: &str, value: impl Into<String>) -> Self {
        let value = value.into();
        match self.attributes.iter_mut().find(|(existing, _)| existing == name) {
            Some((_, existing)) => *existing = value,
            None => self.attributes.push((name.to_owned(), value)),
        }
        self
    }

    /// Morphs the changed elements instead of replacing them: `method="morph"`. For `replace`,
    /// `update` and `refresh`.
    pub fn morph(self) -> Self {
        self.attr("method", "morph")
    }

    /// Keeps the scroll position when the page refreshes: `scroll="preserve"`. For `refresh`.
    pub fn preserve_scroll(self) -> Self {
        self.attr("scroll", "preserve")
    }

    /// Whether the `<turbo-stream>` element has this attribute.
    #[must_use]
    pub fn has_attr(&self, name: &str) -> bool {
        self.attributes.iter().any(|(existing, _)| existing == name)
    }

    /// The stream's action, such as `append`.
    #[must_use]
    pub fn action_name(&self) -> &str {
        &self.action
    }

    /// Renders the `<turbo-stream>` element, rendering its content first.
    ///
    /// # Errors
    ///
    /// Fails when the stream's content is a view that can't render, or an attribute's name isn't
    /// valid, such as a name with a space or a quote.
    pub fn render(&self) -> laravel::Result<Html> {
        let mut attributes = Attributes::new();
        attributes.insert("action", self.action.as_str())?;
        match &self.selector {
            Some(Selector::Id(id)) => attributes.insert("target", id.as_str())?,
            Some(Selector::Css(selector)) => attributes.insert("targets", selector.as_str())?,
            None => {}
        }
        for (name, value) in &self.attributes {
            attributes.insert(name, value.as_str())?;
        }

        let content = match &self.content {
            Some(content) => format!("<template>{}</template>", content.render()?),
            None => String::new(),
        };

        Ok(Html::raw(format!(
            "<turbo-stream {attributes}>{content}</turbo-stream>"
        )))
    }
}

/// Several streams in one response, which Turbo applies in order.
#[derive(Debug, Clone, Default)]
#[must_use = "streams do nothing unless they're returned"]
pub struct Streams(Vec<Stream>);

impl Streams {
    /// Adds a stream after the others.
    pub fn push(mut self, stream: Stream) -> Self {
        self.0.push(stream);
        self
    }

    /// Renders every stream, one after the other.
    ///
    /// # Errors
    ///
    /// Fails when a stream's content is a view that can't render.
    pub fn render(&self) -> laravel::Result<Html> {
        let mut markup = String::new();
        for stream in &self.0 {
            markup.push_str(stream.render()?.as_str());
        }
        Ok(Html::raw(markup))
    }
}

impl FromIterator<Stream> for Streams {
    fn from_iter<I: IntoIterator<Item = Stream>>(streams: I) -> Self {
        Self(streams.into_iter().collect())
    }
}

impl IntoIterator for Streams {
    type Item = Stream;
    type IntoIter = std::vec::IntoIter<Stream>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Combines streams into one response, which Turbo applies in order.
///
/// ```no_run
/// use turbo::stream;
///
/// let response = turbo::streams([
///     stream::append("comments", "Hi"),
///     stream::update("comments_count", "1"),
/// ]);
/// ```
pub fn streams(streams: impl IntoIterator<Item = Stream>) -> Streams {
    streams.into_iter().collect()
}

impl IntoResponse for Stream {
    fn into_response(self) -> Response {
        respond(self.render())
    }
}

impl IntoResponse for Streams {
    fn into_response(self) -> Response {
        respond(self.render())
    }
}

fn respond(markup: laravel::Result<Html>) -> Response {
    match markup {
        Ok(html) => html.into_response().with_header("content-type", CONTENT_TYPE),
        Err(error) => error.into_response(),
    }
}

macro_rules! content_actions {
    ($($(#[$doc:meta])* $name:ident, $all:ident => $action:literal;)*) => {$(
        $(#[$doc])*
        pub fn $name(target: impl Into<Target>, content: impl Into<Content>) -> Stream {
            Stream::new($action).with_target(target).content(content)
        }

        #[doc = concat!("Like [`", stringify!($name), "`], for every element that matches a CSS selector.")]
        pub fn $all(selector: &str, content: impl Into<Content>) -> Stream {
            Stream::new($action).with_targets(selector).content(content)
        }
    )*};
}

content_actions! {
    /// Adds the content to the end of the target's children.
    append, append_all => "append";
    /// Adds the content to the start of the target's children.
    prepend, prepend_all => "prepend";
    /// Replaces the target, element included, with the content.
    replace, replace_all => "replace";
    /// Replaces the target's children with the content, keeping the element.
    update, update_all => "update";
    /// Inserts the content before the target.
    before, before_all => "before";
    /// Inserts the content after the target.
    after, after_all => "after";
}

/// Removes the target from the page.
pub fn remove(target: impl Into<Target>) -> Stream {
    Stream::new("remove").with_target(target)
}

/// Removes every element that matches a CSS selector.
pub fn remove_all(selector: &str) -> Stream {
    Stream::new("remove").with_targets(selector)
}

/// Tells Turbo to refresh the page. Chain [`morph`](Stream::morph) and
/// [`preserve_scroll`](Stream::preserve_scroll) to refresh in place.
pub fn refresh() -> Stream {
    Stream::new("refresh")
}

/// A custom stream action, for actions you add to Turbo's `StreamActions` in JavaScript.
///
/// ```
/// use turbo::stream;
///
/// let log = stream::action("console_log").attr("message", "Hello");
/// let highlight = stream::action("highlight").target("comment_7").content("Updated");
/// ```
pub fn action(name: &str) -> Stream {
    Stream::new(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(stream: &Stream) -> String {
        stream.render().expect("the stream renders").into_string()
    }

    #[test]
    fn content_actions_wrap_their_content_in_a_template() {
        assert_eq!(
            render(&append("comments", Html::raw("<p>Hi</p>"))),
            r#"<turbo-stream action="append" target="comments"><template><p>Hi</p></template></turbo-stream>"#
        );
        for (stream, action) in [
            (prepend("x", "a"), "prepend"),
            (replace("x", "a"), "replace"),
            (update("x", "a"), "update"),
            (before("x", "a"), "before"),
            (after("x", "a"), "after"),
        ] {
            assert_eq!(
                render(&stream),
                format!(r#"<turbo-stream action="{action}" target="x"><template>a</template></turbo-stream>"#)
            );
        }
    }

    #[test]
    fn all_variants_use_a_css_selector() {
        assert_eq!(
            render(&update_all(".count", "3")),
            r#"<turbo-stream action="update" targets=".count"><template>3</template></turbo-stream>"#
        );
        assert_eq!(
            render(&remove_all(".notification")),
            r#"<turbo-stream action="remove" targets=".notification"></turbo-stream>"#
        );
    }

    #[test]
    fn remove_and_refresh_have_no_content() {
        assert_eq!(
            render(&remove("comment_7")),
            r#"<turbo-stream action="remove" target="comment_7"></turbo-stream>"#
        );
        assert_eq!(render(&refresh()), r#"<turbo-stream action="refresh"></turbo-stream>"#);
    }

    #[test]
    fn modifiers_add_attributes() {
        assert_eq!(
            render(&replace("post_1", "a").morph()),
            r#"<turbo-stream action="replace" target="post_1" method="morph"><template>a</template></turbo-stream>"#
        );
        assert_eq!(
            render(&refresh().morph().preserve_scroll()),
            r#"<turbo-stream action="refresh" method="morph" scroll="preserve"></turbo-stream>"#
        );
    }

    #[test]
    fn attributes_replace_ones_of_the_same_name() {
        assert_eq!(
            render(&refresh().attr("request-id", "a").attr("request-id", "b")),
            r#"<turbo-stream action="refresh" request-id="b"></turbo-stream>"#
        );
    }

    #[test]
    fn text_is_escaped_and_html_is_not() {
        assert_eq!(
            render(&update("x", "<b>\"Tom\" & 'Jerry'</b>")),
            r#"<turbo-stream action="update" target="x"><template>&lt;b&gt;&quot;Tom&quot; &amp; &#x27;Jerry&#x27;&lt;&#x2f;b&gt;</template></turbo-stream>"#
        );
        assert_eq!(
            render(&update("x", Html::raw("<b>bold</b>"))),
            r#"<turbo-stream action="update" target="x"><template><b>bold</b></template></turbo-stream>"#
        );
    }

    #[test]
    fn attribute_values_are_escaped() {
        assert_eq!(
            render(&remove("a\"><script>")),
            r#"<turbo-stream action="remove" target="a&quot;&gt;&lt;script&gt;"></turbo-stream>"#
        );
    }

    #[test]
    fn invalid_attribute_names_fail_to_render() {
        assert!(action("x").attr("onload=\"alert(1)\" data-x", "y").render().is_err());
    }

    #[test]
    fn custom_actions_take_any_target_attributes_and_content() {
        assert_eq!(
            render(&action("console_log").attr("message", "hi")),
            r#"<turbo-stream action="console_log" message="hi"></turbo-stream>"#
        );
        assert_eq!(
            render(&action("highlight").target("comment_7").content("x")),
            r#"<turbo-stream action="highlight" target="comment_7"><template>x</template></turbo-stream>"#
        );
        assert_eq!(
            render(&action("highlight").target("a").targets(".b")),
            r#"<turbo-stream action="highlight" targets=".b"></turbo-stream>"#
        );
    }

    #[test]
    fn streams_render_in_order() {
        let markup = streams([remove("a"), remove("b")]).push(remove("c")).render().unwrap();

        assert_eq!(
            markup.as_str(),
            concat!(
                r#"<turbo-stream action="remove" target="a"></turbo-stream>"#,
                r#"<turbo-stream action="remove" target="b"></turbo-stream>"#,
                r#"<turbo-stream action="remove" target="c"></turbo-stream>"#,
            )
        );
    }
}
