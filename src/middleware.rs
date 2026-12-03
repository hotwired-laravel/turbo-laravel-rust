use std::sync::{Arc, Mutex};

use laravel::context;
use laravel::http::{Method, Middleware as LaravelMiddleware, Next, Request, Response, StatusCode};
use laravel::routing::{CurrentRoute, RouteHandler};
use laravel::session::Session;

use crate::RequestExt;

/// The hidden context key that holds the request's `X-Turbo-Request-Id`.
pub(crate) const REQUEST_ID: &str = "turbo.request_id";

/// The view data that tells templates whether the request comes from a Hotwire Native app.
pub(crate) const NATIVE: &str = "__turbo_native";

/// Turbo's middleware for the `web` group. [`TurboServiceProvider`](crate::TurboServiceProvider)
/// registers it.
///
/// - After a Turbo request that isn't a `GET`, it turns a `302 Found` into a `303 See Other`, so
///   Turbo follows the redirect with a `GET`.
/// - When a form inside a Turbo Frame fails validation, laravel redirects back to the page around
///   the frame. The middleware redirects to the form's own page instead, following the
///   [resource](laravel::routing::resource) convention: from `…::store` on `/posts` to
///   `/posts/create`, and from `…::update` on `/posts/{post}` to `/posts/{post}/edit`. Use
///   [`redirect_frame_failures`](Self::redirect_frame_failures) for other routes, and
///   [`without_frame_redirects`](Self::without_frame_redirects) when a resource has no such pages.
/// - It keeps the request's `X-Turbo-Request-Id` in the context, so `refresh` streams broadcast
///   while handling the request don't refresh the page that sent it.
/// - It tells templates whether the request comes from a Hotwire Native app, for `is_native()`.
///
/// The middleware runs before the session starts, so it sees the errors a failed validation
/// flashes. Register it with [`prepend`](laravel::http::MiddlewareGroup::prepend):
///
/// ```no_run
/// use laravel::Application;
///
/// Application::configure().with_middleware(|middleware, _| {
///     middleware.web(|web| {
///         web.remove::<turbo::Middleware>();
///         web.prepend(turbo::Middleware::new().without_frame_redirects());
///     });
/// });
/// ```
#[derive(Clone, Default)]
pub struct Middleware {
    without_frame_redirects: bool,
    frame_redirects: Vec<FrameRedirect>,
}

/// Whether a route is the one a mapping redirects from.
type MatchesRoute = Arc<dyn Fn(&CurrentRoute) -> bool + Send + Sync>;

/// The URL a mapping redirects to, from the current route's parameters.
type RedirectUrl = Arc<dyn Fn(&CurrentRoute) -> Option<String> + Send + Sync>;

#[derive(Clone)]
struct FrameRedirect {
    from: MatchesRoute,
    to: RedirectUrl,
}

impl Middleware {
    /// The middleware with every behavior on.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Leaves redirects after a failed validation in a Turbo Frame alone.
    #[must_use]
    pub fn without_frame_redirects(mut self) -> Self {
        self.without_frame_redirects = true;
        self
    }

    /// When validation fails in a Turbo Frame on the `from` handler's route, redirects to the `to`
    /// handler's route, for handlers outside the `store` → `create` and `update` → `edit`
    /// convention.
    ///
    /// ```no_run
    /// # mod posts { pub async fn publish() {} pub async fn edit() {} }
    /// let middleware = turbo::Middleware::new().redirect_frame_failures(posts::publish, posts::edit);
    /// ```
    #[must_use]
    pub fn redirect_frame_failures<F, FT, T, TT>(mut self, from: F, to: T) -> Self
    where
        F: RouteHandler<FT> + Copy + Send + Sync + 'static,
        T: RouteHandler<TT> + Copy + Send + Sync + 'static,
    {
        self.frame_redirects.push(FrameRedirect {
            from: Arc::new(move |route| route.is(from)),
            to: Arc::new(move |route| laravel::url::route(to, route.params().to_vec()).ok()),
        });
        self
    }

    /// The form route to redirect to after a failed validation in a Turbo Frame.
    fn frame_redirect(&self, request: &Seen, session: Option<&Session>, response: &Response) -> Option<String> {
        if self.without_frame_redirects || !request.from_frame || !response.status().is_redirection() {
            return None;
        }
        if !session.is_some_and(|session| session.has("errors")) {
            return None;
        }

        let current = request.route.as_ref()?;
        match self.frame_redirects.iter().find(|redirect| (redirect.from)(current)) {
            Some(redirect) => (redirect.to)(current),
            None => form_uri(current.handler(), current.uri())
                .and_then(|pattern| fill(&pattern, current))
                .map(|path| laravel::url::to(&path)),
        }
    }
}

impl LaravelMiddleware for Middleware {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        if let Some(id) = request.turbo_request_id() {
            context::add_hidden(REQUEST_ID, id.to_owned());
        }
        laravel::view::share(NATIVE, request.is_native());

        let seen = Seen {
            turbo_visit: request.wants_turbo_stream() && request.method() != Method::GET,
            from_frame: request.turbo_frame().is_some(),
            route: request.current_route().cloned(),
        };
        let probe = SessionProbe::default();
        request.extensions_mut().insert(probe.clone());

        let mut response = next.run(request).await;

        let session = probe.0.lock().expect("the session probe isn't poisoned").clone();
        if let Some(location) = self.frame_redirect(&seen, session.as_ref(), &response) {
            response = response.with_header("location", location);
        }

        if seen.turbo_visit && response.status() == StatusCode::FOUND {
            *response.status_mut() = StatusCode::SEE_OTHER;
        }

        Ok(response)
    }
}

/// What the middleware reads from the request before `next.run` takes it.
struct Seen {
    turbo_visit: bool,
    from_frame: bool,
    route: Option<CurrentRoute>,
}

/// Carries the request's session from inside the `web` group, where the session has started, out
/// to [`Middleware`], which runs before it.
#[derive(Clone, Default)]
pub(crate) struct SessionProbe(Arc<Mutex<Option<Session>>>);

/// Hands the session to [`Middleware`]. The provider appends it to the `web` group.
#[derive(Clone, Copy, Default)]
pub(crate) struct CaptureSession;

impl LaravelMiddleware for CaptureSession {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if let (Some(probe), Ok(session)) = (request.extension::<SessionProbe>(), request.session()) {
            *probe.0.lock().expect("the session probe isn't poisoned") = Some(session.clone());
        }

        Ok(next.run(request).await)
    }
}

/// The URI pattern of the form that submits to `handler`, following the resource convention:
/// `…::store` on `/posts` has its form on `…::create` at `/posts/create`, and `…::update` on
/// `/posts/{post}` has its form on `…::edit` at `/posts/{post}/edit`.
fn form_uri(handler: &str, uri: &str) -> Option<String> {
    let (_, action) = handler.rsplit_once("::")?;
    let suffix = match action {
        "store" => "create",
        "update" => "edit",
        _ => return None,
    };

    Some(format!("{}/{suffix}", uri.trim_end_matches('/')))
}

/// Fills a URI pattern's placeholders, such as `{post}`, `{post:slug}` or `{page?}`, with the
/// current route's parameters of the same name. Returns `None` when a required one is missing.
fn fill(pattern: &str, current: &CurrentRoute) -> Option<String> {
    let mut path = String::with_capacity(pattern.len());
    let mut rest = pattern;

    while let Some(start) = rest.find('{') {
        let end = start + rest[start..].find('}')?;
        path.push_str(&rest[..start]);

        let placeholder = &rest[start + 1..end];
        let optional = placeholder.ends_with('?');
        let name = placeholder.trim_end_matches('?');
        let name = name.split_once(':').map_or(name, |(name, _)| name);

        match current.param(name) {
            Some(value) => encode_segment(value, &mut path),
            None if optional => {
                if path.ends_with('/') && path.len() > 1 {
                    path.pop();
                }
            }
            None => return None,
        }

        rest = &rest[end + 1..];
    }
    path.push_str(rest);

    Some(path)
}

/// Percent-encodes a path segment, keeping the characters RFC 3986 allows unencoded.
fn encode_segment(segment: &str, path: &mut String) {
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&byte) {
            path.push(char::from(byte));
        } else {
            path.push_str(&format!("%{byte:02X}"));
        }
    }
}
