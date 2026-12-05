use std::future::Future;

use axum::response::{IntoResponse, Response};

use crate::Context;

/// A function that handles a request.
///
/// Implemented for both plain closures (`|ctx: Context| "hi"`) and async ones
/// (`|ctx: Context| async { "hi" }`). The `M` parameter only tells the two apart;
/// you never name it yourself.
pub trait Handler<M>: Clone + Send + Sync + 'static {
    fn call(&self, ctx: Context) -> impl Future<Output = Response> + Send;
}

#[doc(hidden)]
pub mod marker {
    pub struct SyncHandler;
    pub struct AsyncHandler;
}

impl<F, R> Handler<marker::SyncHandler> for F
where
    F: Fn(Context) -> R + Clone + Send + Sync + 'static,
    R: IntoResponse,
{
    fn call(&self, ctx: Context) -> impl Future<Output = Response> + Send {
        let response = self(ctx).into_response();
        async move { response }
    }
}

impl<F, Fut> Handler<marker::AsyncHandler> for F
where
    F: Fn(Context) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future + Send,
    Fut::Output: IntoResponse,
{
    fn call(&self, ctx: Context) -> impl Future<Output = Response> + Send {
        let future = self(ctx);
        async move { future.await.into_response() }
    }
}
