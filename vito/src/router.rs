use axum::extract::Request;
use axum::http::Method;
use axum::response::IntoResponse;
use axum::routing::{self, MethodFilter};

use crate::{Context, Handler};

/// Collects routes. You get one inside [`App::with_router`](crate::App::with_router).
#[derive(Default)]
pub struct Router {
    inner: axum::Router,
    /// What the API docs need to know about the routes.
    #[cfg(feature = "openapi")]
    routes: Vec<crate::openapi::Route>,
}

impl Router {
    pub fn get<M>(&mut self, path: &str, handler: impl Handler<M>) -> &mut Self {
        self.route(Method::GET, path, handler)
    }

    pub fn post<M>(&mut self, path: &str, handler: impl Handler<M>) -> &mut Self {
        self.route(Method::POST, path, handler)
    }

    pub fn put<M>(&mut self, path: &str, handler: impl Handler<M>) -> &mut Self {
        self.route(Method::PUT, path, handler)
    }

    pub fn patch<M>(&mut self, path: &str, handler: impl Handler<M>) -> &mut Self {
        self.route(Method::PATCH, path, handler)
    }

    pub fn delete<M>(&mut self, path: &str, handler: impl Handler<M>) -> &mut Self {
        self.route(Method::DELETE, path, handler)
    }

    pub(crate) fn into_inner(self) -> axum::Router {
        self.inner
    }

    /// Adds the API docs for the routes added so far.
    #[cfg(feature = "openapi")]
    pub(crate) fn with_docs(mut self, openapi: &crate::OpenApi) -> Self {
        use axum::body::Bytes;
        use axum::http::header::CONTENT_TYPE;
        use axum::response::Html;

        let json = Bytes::from(openapi.document(&self.routes).to_string());
        let html = Bytes::from(openapi.docs_html());
        self.inner = self
            .inner
            .route(
                openapi.json_path(),
                routing::get(|| async { ([(CONTENT_TYPE, "application/json")], json) }),
            )
            .route(openapi.docs_path(), routing::get(|| async { Html(html) }));
        self
    }

    fn route<M, H: Handler<M>>(&mut self, method: Method, path: &str, handler: H) -> &mut Self {
        #[cfg(feature = "openapi")]
        self.routes.push(crate::openapi::Route {
            method: method.to_string(),
            path: path.to_owned(),
            handler: std::any::TypeId::of::<H>(),
        });

        let filter = MethodFilter::try_from(method).expect("a standard HTTP method");
        self.inner =
            std::mem::take(&mut self.inner).route(path, routing::on(filter, adapt(handler)));
        self
    }
}

/// Wraps a vito handler in an axum handler that takes the whole request.
fn adapt<M, H: Handler<M>>(
    handler: H,
) -> impl Fn(Request) -> std::pin::Pin<Box<dyn Future<Output = axum::response::Response> + Send>>
+ Clone
+ Send
+ Sync
+ 'static {
    move |request: Request| {
        let handler = handler.clone();
        Box::pin(async move {
            match Context::read(request).await {
                Ok(ctx) => handler.call(ctx).await,
                Err(err) => err.into_response(),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn accepts_sync_and_async_handlers() {
        let mut router = Router::default();
        router
            .get("/", |_ctx: Context| "sync")
            .post("/", |_ctx: Context| async { "async" })
            .delete("/items", |ctx: Context| ctx.uri().to_string());
    }

    async fn send(router: Router, request: Request) -> (u16, String) {
        let response = router.into_inner().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn reads_path_params() {
        for (uri, status, body) in [
            ("/7/a%20b", 200, "7 a b"),
            ("/abc/x", 404, r#"{"message":"Not found."}"#),
            ("/7/%FF", 400, r#"{"message":"The URL is invalid."}"#),
        ] {
            let mut router = Router::default();
            router.get("/{id}/{name}", |ctx: Context| -> crate::Result<String> {
                let id: i64 = ctx.param("id")?;
                let name: String = ctx.param("name")?;
                Ok(format!("{id} {name}"))
            });
            let request = Request::get(uri).body(Body::empty()).unwrap();
            assert_eq!(
                send(router, request).await,
                (status, body.to_owned()),
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn limits_json_bodies_and_keeps_them_for_into_request() {
        for (size, expected) in [(1000, 200), (3_000_000, 413)] {
            let mut router = Router::default();
            router.post("/", |ctx: Context| async {
                let body = ctx.into_request().into_body();
                to_bytes(body, usize::MAX).await.unwrap().len().to_string()
            });
            let request = Request::post("/")
                .header("content-type", "application/json")
                .body(Body::from(vec![b' '; size]))
                .unwrap();
            let (status, body) = send(router, request).await;
            assert_eq!(status, expected);
            if status == 200 {
                assert_eq!(body, size.to_string());
            }
        }
    }
}
