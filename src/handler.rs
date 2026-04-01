use crate::extract::{FromRequest, PathParams};
use crate::response::{IntoResponse, Response};
use bytes::Bytes;
use std::future::Future;
use std::pin::Pin;

/// A boxed future returning a response.
pub type BoxFuture = Pin<Box<dyn Future<Output = Response> + Send>>;

/// Type-erased handler stored in the router.
pub trait ErasedHandler: Send + Sync {
    fn call(
        &self,
        parts: http::request::Parts,
        body: Option<Bytes>,
        params: PathParams,
    ) -> BoxFuture;
}

/// Trait for async functions that can serve as request handlers.
///
/// Automatically implemented for async functions with up to 4 extractors
/// that return something implementing `IntoResponse`.
pub trait Handler<T>: Clone + Send + Sync + 'static {
    fn call(
        self,
        parts: http::request::Parts,
        body: Option<Bytes>,
        params: PathParams,
    ) -> BoxFuture;
}

/// Wrapper to store a typed Handler as an ErasedHandler.
pub struct HandlerWrapper<F, T> {
    handler: F,
    _marker: std::marker::PhantomData<T>,
}

impl<F, T> HandlerWrapper<F, T> {
    pub fn new(handler: F) -> Self {
        Self {
            handler,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<F: Clone, T> Clone for HandlerWrapper<F, T> {
    fn clone(&self) -> Self {
        Self {
            handler: self.handler.clone(),
            _marker: std::marker::PhantomData,
        }
    }
}

impl<F, T> ErasedHandler for HandlerWrapper<F, T>
where
    F: Handler<T> + Clone + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    fn call(
        &self,
        parts: http::request::Parts,
        body: Option<Bytes>,
        params: PathParams,
    ) -> BoxFuture {
        Handler::call(self.handler.clone(), parts, body, params)
    }
}

// ── Handler implementations for async functions with 0..5 extractors ────

impl<F, Fut, Res> Handler<()> for F
where
    F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Res> + Send + 'static,
    Res: IntoResponse,
{
    fn call(
        self,
        _parts: http::request::Parts,
        _body: Option<Bytes>,
        _params: PathParams,
    ) -> BoxFuture {
        Box::pin(async move { (self)().await.into_response() })
    }
}

macro_rules! impl_handler {
    ($($T:ident),+) => {
        #[allow(non_snake_case)]
        impl<F, Fut, Res, $($T,)+> Handler<($($T,)+)> for F
        where
            F: FnOnce($($T,)+) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = Res> + Send + 'static,
            Res: IntoResponse,
            $($T: FromRequest + Send + 'static,)+
        {
            fn call(
                self,
                parts: http::request::Parts,
                mut body: Option<Bytes>,
                params: PathParams,
            ) -> BoxFuture {
                Box::pin(async move {
                    $(
                        let $T = match $T::from_request(&parts, &mut body, &params).await {
                            Ok(v) => v,
                            Err(e) => {
                                let err: crate::error::FluxError = e.into();
                                return err.into_response();
                            }
                        };
                    )+
                    (self)($($T,)+).await.into_response()
                })
            }
        }
    };
}

impl_handler!(T1);
impl_handler!(T1, T2);
impl_handler!(T1, T2, T3);
impl_handler!(T1, T2, T3, T4);
impl_handler!(T1, T2, T3, T4, T5);
