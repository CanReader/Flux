use bytes::Bytes;
use http::header::{self, HeaderValue};
use http_body_util::Full;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tower_layer::Layer;
use tower_service::Service;

/// CORS configuration.
#[derive(Clone)]
pub struct Cors {
    allow_origin: HeaderValue,
    allow_methods: HeaderValue,
    allow_headers: HeaderValue,
    max_age: HeaderValue,
}

impl Cors {
    /// Allow all origins, methods, and headers.
    pub fn permissive() -> Self {
        Self {
            allow_origin: HeaderValue::from_static("*"),
            allow_methods: HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS"),
            allow_headers: HeaderValue::from_static("*"),
            max_age: HeaderValue::from_static("86400"),
        }
    }

    /// Restrict to a specific origin.
    pub fn origin(mut self, origin: &str) -> Self {
        self.allow_origin = HeaderValue::from_str(origin).unwrap_or(HeaderValue::from_static("*"));
        self
    }
}

/// Tower layer for CORS.
#[derive(Clone)]
pub struct CorsLayer {
    cors: Cors,
}

impl CorsLayer {
    pub fn new(cors: Cors) -> Self {
        Self { cors }
    }

    pub fn permissive() -> Self {
        Self {
            cors: Cors::permissive(),
        }
    }
}

impl<S> Layer<S> for CorsLayer {
    type Service = CorsService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CorsService {
            inner,
            cors: self.cors.clone(),
        }
    }
}

#[derive(Clone)]
pub struct CorsService<S> {
    inner: S,
    cors: Cors,
}

impl<S> Service<http::Request<hyper::body::Incoming>> for CorsService<S>
where
    S: Service<
            http::Request<hyper::body::Incoming>,
            Response = http::Response<Full<Bytes>>,
            Error = Infallible,
        > + Clone
        + Send
        + 'static,
    S::Future: Send,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: http::Request<hyper::body::Incoming>) -> Self::Future {
        let cors = self.cors.clone();

        if req.method() == http::Method::OPTIONS {
            return Box::pin(async move {
                let mut res = http::Response::new(Full::new(Bytes::new()));
                *res.status_mut() = http::StatusCode::NO_CONTENT;
                inject_cors_headers(res.headers_mut(), &cors);
                Ok(res)
            });
        }

        let fut = self.inner.call(req);

        Box::pin(async move {
            let mut res = fut.await?;
            inject_cors_headers(res.headers_mut(), &cors);
            Ok(res)
        })
    }
}

fn inject_cors_headers(headers: &mut http::HeaderMap, cors: &Cors) {
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, cors.allow_origin.clone());
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, cors.allow_methods.clone());
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, cors.allow_headers.clone());
    headers.insert(header::ACCESS_CONTROL_MAX_AGE, cors.max_age.clone());
}
