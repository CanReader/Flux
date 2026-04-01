use bytes::Bytes;
use http_body_util::Full;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Instant;
use tower_layer::Layer;
use tower_service::Service;

/// Tower layer that logs request method, path, status, and latency.
#[derive(Clone)]
pub struct LoggerLayer;

impl LoggerLayer {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LoggerLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> Layer<S> for LoggerLayer {
    type Service = LoggerService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        LoggerService { inner }
    }
}

#[derive(Clone)]
pub struct LoggerService<S> {
    inner: S,
}

impl<S> Service<http::Request<hyper::body::Incoming>> for LoggerService<S>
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
        let method = req.method().clone();
        let path = req.uri().path().to_string();
        let start = Instant::now();
        let fut = self.inner.call(req);

        Box::pin(async move {
            let res = fut.await;
            let elapsed = start.elapsed();
            match &res {
                Ok(response) => {
                    tracing::info!(
                        "{} {} -> {} ({:.2?})",
                        method,
                        path,
                        response.status(),
                        elapsed,
                    );
                }
                Err(_) => unreachable!(),
            }
            res
        })
    }
}
