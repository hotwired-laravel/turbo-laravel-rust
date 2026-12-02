use laravel::http::Request;

use crate::stream::MIME_TYPE;

/// Turbo's request headers, as methods on [`Request`].
///
/// ```no_run
/// use laravel::http::{IntoResponse, Redirect, Request, Response};
/// use turbo::{RequestExt, stream};
///
/// async fn destroy(request: Request) -> Response {
///     if request.wants_turbo_stream() {
///         return stream::remove("comment_7").into_response();
///     }
///
///     Redirect::back().into_response()
/// }
/// ```
pub trait RequestExt {
    /// Whether the request accepts a Turbo Stream response: its `Accept` header lists
    /// `text/vnd.turbo-stream.html`, as Turbo's form submissions do.
    fn wants_turbo_stream(&self) -> bool;

    /// The id of the Turbo Frame that made the request, from the `Turbo-Frame` header.
    fn turbo_frame(&self) -> Option<&str>;

    /// Whether the Turbo Frame with this id made the request.
    fn was_from_turbo_frame(&self, id: &str) -> bool;

    /// The id Turbo gives the request, from the `X-Turbo-Request-Id` header. A `refresh` stream
    /// that carries it doesn't refresh the page that made the request.
    fn turbo_request_id(&self) -> Option<&str>;

    /// Whether the request comes from a [Hotwire Native](https://native.hotwired.dev) app: its
    /// `User-Agent` contains `Hotwire Native`, or `Turbo Native` for older apps.
    fn is_native(&self) -> bool;
}

impl RequestExt for Request {
    fn wants_turbo_stream(&self) -> bool {
        self.header("accept").is_some_and(|accept| accept.contains(MIME_TYPE))
    }

    fn turbo_frame(&self) -> Option<&str> {
        self.header("turbo-frame").filter(|id| !id.is_empty())
    }

    fn was_from_turbo_frame(&self, id: &str) -> bool {
        self.turbo_frame() == Some(id)
    }

    fn turbo_request_id(&self) -> Option<&str> {
        self.header("x-turbo-request-id").filter(|id| !id.is_empty())
    }

    fn is_native(&self) -> bool {
        self.header("user-agent")
            .is_some_and(|agent| agent.contains("Hotwire Native") || agent.contains("Turbo Native"))
    }
}
