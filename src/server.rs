use crate::router::Router;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use hyper_util::service::TowerToHyperService;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_layer::Layer;
use tower_service::Service;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The core Flux service that bridges the Router to hyper/tower.
#[derive(Clone)]
pub struct FluxService {
    router: Arc<Router>,
}

impl Service<http::Request<Incoming>> for FluxService {
    type Response = http::Response<Full<Bytes>>;
    type Error = Infallible;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(
        &mut self,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: http::Request<Incoming>) -> Self::Future {
        let router = self.router.clone();

        Box::pin(async move {
            let (parts, body) = req.into_parts();

            let body_bytes = match body.collect().await {
                Ok(collected) => Some(collected.to_bytes()),
                Err(_) => None,
            };

            Ok(router.handle(parts, body_bytes).await)
        })
    }
}

/// Server builder with fluent configuration API.
///
/// ```ignore
/// Server::bind("0.0.0.0:3000")
///     .serve(router)
///     .await?;
/// ```
pub struct Server {
    addr: SocketAddr,
}

impl Server {
    pub fn bind(addr: &str) -> Self {
        Self {
            addr: addr.parse().expect("Invalid socket address"),
        }
    }

    /// Serve a router directly.
    pub async fn serve(self, router: Router) -> Result<(), BoxError> {
        let router = Arc::new(router);
        let listener = tokio::net::TcpListener::bind(self.addr).await?;

        tracing::info!("Flux listening on http://{}", self.addr);

        loop {
            let (stream, remote_addr) = listener.accept().await?;
            let router = router.clone();

            tokio::spawn(async move {
                let service = FluxService { router };
                let hyper_svc = TowerToHyperService::new(service);
                let io = TokioIo::new(stream);

                if let Err(e) = hyper_util::server::conn::auto::Builder::new(
                    hyper_util::rt::TokioExecutor::new(),
                )
                .serve_connection(io, hyper_svc)
                .await
                {
                    tracing::error!("Connection error from {remote_addr}: {e}");
                }
            });
        }
    }

    /// Serve a router wrapped with a tower layer stack.
    pub async fn serve_with_layer<L, S>(self, router: Router, layer: L) -> Result<(), BoxError>
    where
        L: Layer<FluxService, Service = S> + Clone + Send + Sync + 'static,
        S: Service<
                http::Request<Incoming>,
                Response = http::Response<Full<Bytes>>,
            > + Clone
            + Send
            + 'static,
        S::Error: Into<BoxError> + Send,
        S::Future: Send,
    {
        let router = Arc::new(router);
        let listener = tokio::net::TcpListener::bind(self.addr).await?;

        tracing::info!("Flux listening on http://{}", self.addr);

        loop {
            let (stream, remote_addr) = listener.accept().await?;
            let router = router.clone();
            let layer = layer.clone();

            tokio::spawn(async move {
                let base = FluxService { router };
                let service = layer.layer(base);
                let hyper_svc = TowerToHyperService::new(service);
                let io = TokioIo::new(stream);

                if let Err(e) = hyper_util::server::conn::auto::Builder::new(
                    hyper_util::rt::TokioExecutor::new(),
                )
                .serve_connection(io, hyper_svc)
                .await
                {
                    tracing::error!("Connection error from {remote_addr}: {e}");
                }
            });
        }
    }

    /// Serve with graceful shutdown triggered by Ctrl+C.
    pub async fn serve_with_shutdown(self, router: Router) -> Result<(), BoxError> {
        let router = Arc::new(router);
        let listener = tokio::net::TcpListener::bind(self.addr).await?;

        tracing::info!("Flux listening on http://{}", self.addr);
        tracing::info!("Press Ctrl+C to shut down gracefully");

        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, remote_addr) = result?;
                    let router = router.clone();

                    tokio::spawn(async move {
                        let service = FluxService { router };
                        let hyper_svc = TowerToHyperService::new(service);
                        let io = TokioIo::new(stream);

                        if let Err(e) = hyper_util::server::conn::auto::Builder::new(
                            hyper_util::rt::TokioExecutor::new(),
                        )
                        .serve_connection(io, hyper_svc)
                        .await
                        {
                            tracing::error!("Connection error from {remote_addr}: {e}");
                        }
                    });
                }
                _ = &mut shutdown => {
                    tracing::info!("Shutting down gracefully...");
                    break;
                }
            }
        }

        Ok(())
    }
}
