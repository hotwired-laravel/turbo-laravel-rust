//! Testing Turbo responses and broadcasts, with extension traits for laravel's test client and
//! broadcast fake.
//!
//! ```no_run
//! use laravel::testing::prelude::*;
//! use turbo::testing::prelude::*;
//!
//! # async fn example(app: Application) {
//! app.post("/posts/1/comments")
//!     .turbo()
//!     .form([("body", "Hi")])
//!     .await
//!     .assert_turbo_stream()
//!     .count(2)
//!     .has(|s| s.action("append").target("comments").see("Hi"))
//!     .has(|s| s.action("update").target("comments_count"));
//!
//! app.get("/posts/1").from_turbo_frame("comments").await.assert_ok();
//! app.post("/posts").native().await.assert_redirect_recede();
//! # }
//! ```

use std::fmt;

use laravel::broadcast::BroadcastFake;
use laravel::testing::{TestRequest, TestResponse};

use crate::broadcast::EVENT_NAME;
use crate::native::{RECEDE_PATH, REFRESH_PATH, RESUME_PATH};
use crate::stream::MIME_TYPE;

/// The traits, to import with `use turbo::testing::prelude::*`.
pub mod prelude {
    pub use super::{BroadcastFakeExt, TestRequestExt, TestResponseExt};
}

/// Turbo's request headers on laravel's [`TestRequest`].
pub trait TestRequestExt: Sized {
    /// Sends the request as Turbo does when it accepts a stream response.
    fn turbo(self) -> Self;

    /// Sends the request as if the Turbo Frame with this id made it.
    #[expect(
        clippy::wrong_self_convention,
        reason = "named after the PHP package's `fromTurboFrame()`"
    )]
    fn from_turbo_frame(self, id: &str) -> Self;

    /// Sends the request as a Hotwire Native app does.
    fn native(self) -> Self;
}

impl TestRequestExt for TestRequest {
    fn turbo(self) -> Self {
        self.header("accept", format!("{MIME_TYPE}, text/html, application/xhtml+xml"))
    }

    fn from_turbo_frame(self, id: &str) -> Self {
        self.header("turbo-frame", id)
    }

    fn native(self) -> Self {
        self.header("user-agent", "Hotwire Native Test")
    }
}

/// Turbo assertions on laravel's [`TestResponse`].
pub trait TestResponseExt {
    /// Asserts a successful Turbo Stream response, and returns its streams to assert on.
    fn assert_turbo_stream(&self) -> StreamAssertions;

    /// Asserts the response isn't a Turbo Stream response.
    fn assert_not_turbo_stream(&self) -> &Self;

    /// Asserts a redirect that pops a Hotwire Native app's screen.
    fn assert_redirect_recede(&self) -> &Self;

    /// Asserts a redirect that keeps a Hotwire Native app's screen.
    fn assert_redirect_resume(&self) -> &Self;

    /// Asserts a redirect that refreshes a Hotwire Native app's screen.
    fn assert_redirect_refresh(&self) -> &Self;
}

impl TestResponseExt for TestResponse {
    #[track_caller]
    fn assert_turbo_stream(&self) -> StreamAssertions {
        let content_type = self.header("content-type").unwrap_or_default();
        assert!(
            content_type.starts_with(MIME_TYPE),
            "expected a Turbo Stream response, but the content type is `{content_type}`"
        );
        self.assert_ok();

        StreamAssertions {
            streams: parse(&self.text(), &[]),
        }
    }

    #[track_caller]
    fn assert_not_turbo_stream(&self) -> &Self {
        let content_type = self.header("content-type").unwrap_or_default();
        assert!(
            !content_type.starts_with(MIME_TYPE),
            "expected a response that isn't a Turbo Stream, but the content type is `{content_type}`"
        );
        self
    }

    #[track_caller]
    fn assert_redirect_recede(&self) -> &Self {
        assert_native_redirect(self, RECEDE_PATH)
    }

    #[track_caller]
    fn assert_redirect_resume(&self) -> &Self {
        assert_native_redirect(self, RESUME_PATH)
    }

    #[track_caller]
    fn assert_redirect_refresh(&self) -> &Self {
        assert_native_redirect(self, REFRESH_PATH)
    }
}

#[track_caller]
fn assert_native_redirect<'a>(response: &'a TestResponse, path: &str) -> &'a TestResponse {
    response.assert_redirect();
    let location = response.header("location").unwrap_or_default();
    let target = location.split(['?', '#']).next().unwrap_or_default();
    assert!(
        target == path || target.ends_with(path),
        "expected a redirect to `{path}`, but it goes to `{location}`"
    );
    response
}

/// Turbo Stream assertions on laravel's [`BroadcastFake`].
pub trait BroadcastFakeExt {
    /// Asserts a broadcast stream that matches.
    fn assert_turbo_stream_broadcasted(&self, expect: impl Fn(Expect) -> Expect) -> &Self;

    /// Asserts exactly `times` broadcast streams that match.
    fn assert_turbo_stream_broadcasted_times(&self, times: usize, expect: impl Fn(Expect) -> Expect) -> &Self;

    /// Asserts no stream was broadcast.
    fn assert_no_turbo_stream_broadcasted(&self) -> &Self;
}

impl BroadcastFakeExt for BroadcastFake {
    #[track_caller]
    fn assert_turbo_stream_broadcasted(&self, expect: impl Fn(Expect) -> Expect) -> &Self {
        let expected = expect(Expect::default());
        let streams = broadcast_streams(self);
        assert!(
            streams.iter().any(|stream| expected.matches(stream)),
            "expected a broadcast stream {expected}, but none matched among:\n{}",
            list(&streams)
        );
        self
    }

    #[track_caller]
    fn assert_turbo_stream_broadcasted_times(&self, times: usize, expect: impl Fn(Expect) -> Expect) -> &Self {
        let expected = expect(Expect::default());
        let streams = broadcast_streams(self);
        let matched = streams.iter().filter(|stream| expected.matches(stream)).count();
        assert_eq!(
            matched,
            times,
            "expected {times} broadcast streams {expected}, but {matched} matched among:\n{}",
            list(&streams)
        );
        self
    }

    #[track_caller]
    fn assert_no_turbo_stream_broadcasted(&self) -> &Self {
        let streams = broadcast_streams(self);
        assert!(
            streams.is_empty(),
            "expected no broadcast streams, but found:\n{}",
            list(&streams)
        );
        self
    }
}

fn broadcast_streams(fake: &BroadcastFake) -> Vec<ParsedStream> {
    fake.broadcast_named(EVENT_NAME)
        .into_iter()
        .flat_map(|broadcast| {
            let message = broadcast.payload["message"].as_str().unwrap_or_default().to_owned();
            parse(&message, &broadcast.channels)
        })
        .collect()
}

/// The streams of a response, to assert on.
#[derive(Debug)]
pub struct StreamAssertions {
    streams: Vec<ParsedStream>,
}

impl StreamAssertions {
    /// Asserts the number of streams.
    #[track_caller]
    pub fn count(self, expected: usize) -> Self {
        assert_eq!(
            self.streams.len(),
            expected,
            "expected {expected} streams, but found {}:\n{}",
            self.streams.len(),
            list(&self.streams)
        );
        self
    }

    /// Asserts a stream that matches.
    #[track_caller]
    pub fn has(self, expect: impl Fn(Expect) -> Expect) -> Self {
        let expected = expect(Expect::default());
        assert!(
            self.streams.iter().any(|stream| expected.matches(stream)),
            "expected a stream {expected}, but none matched among:\n{}",
            list(&self.streams)
        );
        self
    }

    /// Asserts no stream matches.
    #[track_caller]
    pub fn missing(self, expect: impl Fn(Expect) -> Expect) -> Self {
        let expected = expect(Expect::default());
        assert!(
            !self.streams.iter().any(|stream| expected.matches(stream)),
            "expected no stream {expected}, but one matched among:\n{}",
            list(&self.streams)
        );
        self
    }
}

/// What a stream must look like for [`has`](StreamAssertions::has) and the broadcast assertions.
/// Every condition must hold.
#[derive(Debug, Default, Clone)]
#[must_use]
pub struct Expect {
    attributes: Vec<(String, String)>,
    see: Vec<String>,
    channel: Option<String>,
}

impl Expect {
    /// The stream's action, such as `append`.
    pub fn action(self, action: &str) -> Self {
        self.attr("action", action)
    }

    /// The id of the element the stream changes.
    pub fn target(self, target: &str) -> Self {
        self.attr("target", target)
    }

    /// The CSS selector of the elements the stream changes.
    pub fn targets(self, selector: &str) -> Self {
        self.attr("targets", selector)
    }

    /// An attribute of the `<turbo-stream>` element.
    pub fn attr(mut self, name: &str, value: &str) -> Self {
        self.attributes.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Text in the stream's content.
    pub fn see(mut self, text: &str) -> Self {
        self.see.push(text.to_owned());
        self
    }

    /// A channel the stream was broadcast on, with its `private-` or `presence-` prefix, as in
    /// `private-posts.1`. For broadcasts.
    pub fn channel(mut self, channel: &str) -> Self {
        self.channel = Some(channel.to_owned());
        self
    }

    fn matches(&self, stream: &ParsedStream) -> bool {
        self.attributes.iter().all(|(name, value)| {
            stream
                .attributes
                .iter()
                .any(|(existing, existing_value)| existing == name && existing_value == value)
        }) && self.see.iter().all(|text| stream.content.contains(text.as_str()))
            && self
                .channel
                .as_ref()
                .is_none_or(|channel| stream.channels.iter().any(|existing| existing == channel))
    }
}

impl fmt::Display for Expect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = self
            .attributes
            .iter()
            .map(|(name, value)| format!("{name}=\"{value}\""))
            .collect();
        parts.extend(self.see.iter().map(|text| format!("seeing {text:?}")));
        if let Some(channel) = &self.channel {
            parts.push(format!("on {channel}"));
        }
        if parts.is_empty() {
            f.write_str("of any kind")
        } else {
            write!(f, "with {}", parts.join(", "))
        }
    }
}

/// A `<turbo-stream>` element from a response or broadcast.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedStream {
    attributes: Vec<(String, String)>,
    content: String,
    channels: Vec<String>,
}

impl fmt::Display for ParsedStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("  <turbo-stream")?;
        for (name, value) in &self.attributes {
            write!(f, " {name}=\"{value}\"")?;
        }
        f.write_str(">")?;
        if !self.content.is_empty() {
            write!(f, " {}", self.content)?;
        }
        if !self.channels.is_empty() {
            write!(f, " on {}", self.channels.join(", "))?;
        }
        Ok(())
    }
}

fn list(streams: &[ParsedStream]) -> String {
    if streams.is_empty() {
        return "  (none)".to_owned();
    }
    streams.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
}

/// The `<turbo-stream>` elements in some markup.
fn parse(markup: &str, channels: &[String]) -> Vec<ParsedStream> {
    const OPEN: &str = "<turbo-stream";
    const CLOSE: &str = "</turbo-stream>";

    let mut streams = Vec::new();
    let mut rest = markup;
    while let Some(start) = rest.find(OPEN) {
        rest = &rest[start + OPEN.len()..];
        let Some(tag_end) = rest.find('>') else { break };
        let attributes = parse_attributes(&rest[..tag_end]);
        rest = &rest[tag_end + 1..];

        let end = rest.find(CLOSE).unwrap_or(rest.len());
        let inner = rest[..end].trim();
        let content = inner
            .strip_prefix("<template>")
            .and_then(|inner| inner.strip_suffix("</template>"))
            .unwrap_or(inner)
            .to_owned();
        rest = &rest[(end + CLOSE.len()).min(rest.len())..];

        streams.push(ParsedStream {
            attributes,
            content,
            channels: channels.to_vec(),
        });
    }
    streams
}

fn parse_attributes(tag: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = tag.trim();
    while !rest.is_empty() {
        let name_end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
        let name = rest[..name_end].to_owned();
        rest = rest[name_end..].trim_start();

        let value = if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (value, remaining) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    (&body[..end], &body[(end + 1).min(body.len())..])
                }
                _ => {
                    let end = after.find(char::is_whitespace).unwrap_or(after.len());
                    (&after[..end], &after[end..])
                }
            };
            rest = remaining.trim_start();
            unescape(value)
        } else {
            String::new()
        };

        if !name.is_empty() {
            attributes.push((name, value));
        }
    }
    attributes
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&#x2f;", "/")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_streams_with_and_without_content() {
        let streams = parse(
            concat!(
                r#"<turbo-stream action="append" target="comments"><template><p>Hi</p></template></turbo-stream>"#,
                "\n",
                r#"<turbo-stream action="remove" targets=".a &amp; b"></turbo-stream>"#,
            ),
            &[],
        );

        assert_eq!(streams.len(), 2);
        assert_eq!(
            streams[0].attributes,
            [("action".into(), "append".into()), ("target".into(), "comments".into())]
        );
        assert_eq!(streams[0].content, "<p>Hi</p>");
        assert_eq!(streams[1].attributes[1], ("targets".into(), ".a & b".into()));
        assert_eq!(streams[1].content, "");
    }

    #[test]
    fn expectations_match_every_condition() {
        let stream = &parse(
            r#"<turbo-stream action="update" target="x"><template>3 new</template></turbo-stream>"#,
            &["private-posts.1".into()],
        )[0];

        assert!(
            Expect::default()
                .action("update")
                .target("x")
                .see("new")
                .matches(stream)
        );
        assert!(Expect::default().channel("private-posts.1").matches(stream));
        assert!(!Expect::default().action("append").matches(stream));
        assert!(!Expect::default().see("old").matches(stream));
        assert!(!Expect::default().channel("posts.1").matches(stream));
    }

    #[test]
    fn expectations_describe_themselves() {
        assert_eq!(
            Expect::default().action("append").see("Hi").channel("c").to_string(),
            r#"with action="append", seeing "Hi", on c"#
        );
        assert_eq!(Expect::default().to_string(), "of any kind");
    }
}
