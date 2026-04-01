use crate::extract::PathParams;
use crate::handler::{BoxFuture, ErasedHandler, Handler, HandlerWrapper};
use bytes::Bytes;
use http::Method;
use std::collections::HashMap;
use std::sync::Arc;

/// A high-performance HTTP router with path parameter support.
///
/// Supports static segments, named parameters (`:id`), and wildcard (`*path`).
///
/// ```ignore
/// let router = Router::new()
///     .get("/", index)
///     .get("/users/:id", get_user)
///     .post("/users", create_user)
///     .nest("/api/v1", api_routes());
/// ```
pub struct Router {
    routes: Vec<Route>,
    state_injector: Option<Arc<dyn Fn(&mut http::request::Parts) + Send + Sync>>,
}

struct Route {
    method: Method,
    pattern: RoutePattern,
    handler: Arc<dyn ErasedHandler>,
}

#[derive(Clone, Debug)]
struct RoutePattern {
    segments: Vec<Segment>,
}

#[derive(Clone, Debug)]
enum Segment {
    Static(String),
    Param(String),
    Wildcard(String),
}

impl RoutePattern {
    fn parse(path: &str) -> Self {
        let segments = path
            .trim_start_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|seg| {
                if let Some(name) = seg.strip_prefix(':') {
                    Segment::Param(name.to_string())
                } else if let Some(name) = seg.strip_prefix('*') {
                    Segment::Wildcard(name.to_string())
                } else {
                    Segment::Static(seg.to_string())
                }
            })
            .collect();

        Self { segments }
    }

    fn matches(&self, path: &str) -> Option<PathParams> {
        let parts: Vec<&str> = path
            .trim_start_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        let mut params = HashMap::new();
        let mut i = 0;

        for seg in &self.segments {
            match seg {
                Segment::Static(expected) => {
                    if i >= parts.len() || parts[i] != expected.as_str() {
                        return None;
                    }
                    i += 1;
                }
                Segment::Param(name) => {
                    if i >= parts.len() {
                        return None;
                    }
                    params.insert(name.clone(), parts[i].to_string());
                    i += 1;
                }
                Segment::Wildcard(name) => {
                    if i >= parts.len() {
                        return None;
                    }
                    let rest = parts[i..].join("/");
                    params.insert(name.clone(), rest);
                    return Some(PathParams(params));
                }
            }
        }

        if i == parts.len() {
            Some(PathParams(params))
        } else {
            None
        }
    }
}

impl Router {
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            state_injector: None,
        }
    }

    /// Register shared application state accessible via `State<T>` extractor.
    pub fn with_state<S: Clone + Send + Sync + 'static>(mut self, state: S) -> Self {
        self.state_injector = Some(Arc::new(move |parts: &mut http::request::Parts| {
            parts.extensions.insert(state.clone());
        }));
        self
    }

    /// Register a handler for the given method and path.
    pub fn route<H, T>(mut self, method: Method, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.routes.push(Route {
            method,
            pattern: RoutePattern::parse(path),
            handler: Arc::new(HandlerWrapper::new(handler)),
        });
        self
    }

    pub fn get<H, T>(self, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.route(Method::GET, path, handler)
    }

    pub fn post<H, T>(self, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.route(Method::POST, path, handler)
    }

    pub fn put<H, T>(self, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.route(Method::PUT, path, handler)
    }

    pub fn patch<H, T>(self, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.route(Method::PATCH, path, handler)
    }

    pub fn delete<H, T>(self, path: &str, handler: H) -> Self
    where
        H: Handler<T> + 'static,
        T: Send + Sync + 'static,
    {
        self.route(Method::DELETE, path, handler)
    }

    /// Mount a sub-router under a prefix.
    pub fn nest(mut self, prefix: &str, other: Router) -> Self {
        let prefix = prefix.trim_end_matches('/');
        for route in other.routes {
            let mut segments = RoutePattern::parse(prefix).segments;
            segments.extend(route.pattern.segments);
            self.routes.push(Route {
                method: route.method,
                pattern: RoutePattern { segments },
                handler: route.handler,
            });
        }
        self
    }

    /// Resolve a request to a handler and path parameters.
    pub(crate) fn resolve(
        &self,
        method: &Method,
        path: &str,
    ) -> Option<(Arc<dyn ErasedHandler>, PathParams)> {
        // First try exact method match
        for route in &self.routes {
            if &route.method == method {
                if let Some(params) = route.pattern.matches(path) {
                    return Some((route.handler.clone(), params));
                }
            }
        }
        None
    }

    /// Check if any route matches the path (regardless of method) for 405 detection.
    pub(crate) fn has_path(&self, path: &str) -> bool {
        self.routes.iter().any(|r| r.pattern.matches(path).is_some())
    }

    /// Handle an incoming request.
    pub(crate) fn handle(
        &self,
        mut parts: http::request::Parts,
        body: Option<Bytes>,
    ) -> BoxFuture {
        if let Some(injector) = &self.state_injector {
            injector(&mut parts);
        }

        let path = parts.uri.path().to_string();
        let method = parts.method.clone();

        if let Some((handler, params)) = self.resolve(&method, &path) {
            handler.call(parts, body, params)
        } else if self.has_path(&path) {
            let res = crate::error::FluxError::new(
                http::StatusCode::METHOD_NOT_ALLOWED,
                "Method Not Allowed",
            );
            Box::pin(async move { res.into_response() })
        } else {
            let res = crate::error::FluxError::not_found();
            Box::pin(async move { res.into_response() })
        }
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}
