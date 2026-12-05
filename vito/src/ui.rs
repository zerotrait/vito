//! Pages rendered with Svelte, from the `ui` feature.
//!
//! See [`App::with_ui`](crate::App::with_ui) and [`Context::page`](crate::Context::page).

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION, REFERER, SET_COOKIE, VARY};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeader;
use vito_ui::__private::{clear_cookie, errors_from_body, flash_cookie, read_cookie};
use vito_ui::header::{X_INERTIA, X_INERTIA_LOCATION, X_INERTIA_VERSION};
pub use vito_ui::*;

use crate::{Context, Error};

/// The largest `422` body read to pass its errors on to the next page.
const MAX_ERROR_BODY: usize = 64 * 1024;

/// A `303 See Other` redirect, the response to send after a form is submitted.
///
/// ```
/// use vito::{Context, Response, ui};
///
/// async fn create(ctx: Context) -> Response {
///     // ...
///     ui::redirect("/todos")
/// }
/// ```
pub fn redirect(to: &str) -> Response {
    match HeaderValue::try_from(to) {
        Ok(location) => (StatusCode::SEE_OTHER, [(LOCATION, location)]).into_response(),
        Err(_) => Error::internal(format!("invalid redirect location `{to}`")).into_response(),
    }
}

/// Serves the built files, and handles what the Inertia protocol asks of every request.
pub(crate) fn serve(mut router: axum::Router, shell: Shell) -> axum::Router {
    if let Some(dir) = shell.dist_dir() {
        tracing::info!("Serving the frontend from {}", dir.display());
        // Vite puts a hash of their contents in these file names.
        let assets = SetResponseHeader::overriding(
            ServeDir::new(dir.join("assets")),
            CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
        router = router
            .nest_service("/assets", assets)
            .fallback_service(ServeDir::new(dir));
    } else {
        tracing::info!("Loading the frontend from the Vite dev server");
    }
    router.layer(axum::middleware::from_fn_with_state(
        Arc::new(shell),
        protocol,
    ))
}

/// - Makes the shell available to [`render`].
/// - Sends the client a full page load when its assets are out of date.
/// - Turns a `302` after `PUT`, `PATCH` or `DELETE` into a `303`, so the browser
///   follows it with a `GET`.
/// - Turns a `422` after a form submission into a redirect back, carrying the
///   errors to the page in a cookie.
async fn protocol(State(shell): State<Arc<Shell>>, mut request: Request, next: Next) -> Response {
    request.extensions_mut().insert(shell.clone());
    if !request.headers().contains_key(X_INERTIA) {
        return next.run(request).await;
    }

    let method = request.method().clone();
    if method == Method::GET
        && let Some(version) = request.headers().get(X_INERTIA_VERSION)
        && version != shell.version()
    {
        let url = path_and_query(request.uri());
        return match HeaderValue::try_from(url) {
            Ok(url) => (StatusCode::CONFLICT, [(X_INERTIA_LOCATION, url)]).into_response(),
            Err(_) => next.run(request).await,
        };
    }

    let back = back(request.headers());
    let mut response = next.run(request).await;
    match response.status() {
        StatusCode::FOUND if matches!(method, Method::PUT | Method::PATCH | Method::DELETE) => {
            *response.status_mut() = StatusCode::SEE_OTHER;
            response
        }
        StatusCode::UNPROCESSABLE_ENTITY if method != Method::GET => {
            redirect_with_errors(response, &back).await
        }
        _ => response,
    }
}

async fn redirect_with_errors(response: Response, back: &str) -> Response {
    let (parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ERROR_BODY).await else {
        return Error::internal("the 422 response body is too large").into_response();
    };
    let Some(errors) = errors_from_body(&bytes) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    let mut response = redirect(back);
    if let Ok(cookie) = HeaderValue::try_from(flash_cookie(&errors)) {
        response.headers_mut().insert(SET_COOKIE, cookie);
    }
    response
}

/// The page the request came from, to send the client back to. Only its path is
/// used, so it cannot lead to another site.
fn back(headers: &HeaderMap) -> String {
    headers
        .get(REFERER)
        .and_then(|referer| referer.to_str().ok()?.parse::<Uri>().ok())
        .map_or_else(|| "/".to_owned(), |uri| path_and_query(&uri).to_owned())
}

fn path_and_query(uri: &Uri) -> &str {
    uri.path_and_query().map_or("/", |pq| pq.as_str())
}

/// See [`Context::page`].
pub(crate) fn render(ctx: &Context, component: &str, props: impl Serialize) -> Response {
    let shell: &Arc<Shell> = ctx
        .extensions()
        .get()
        .expect("no frontend: call `App::with_ui(...)` to use `ctx.page()`");

    let mut props = match serde_json::to_value(props) {
        Ok(Value::Object(props)) => props,
        Ok(Value::Null) => Default::default(),
        Ok(_) => return Error::internal("page props must be a struct or a map").into_response(),
        Err(err) => return Error::internal(err).into_response(),
    };
    let flashed = read_cookie(ctx.headers());
    props.entry("errors").or_insert_with(|| {
        flashed
            .clone()
            .unwrap_or_else(|| Value::Object(Default::default()))
    });

    let url = path_and_query(ctx.uri());
    let page = Page::new(component, Value::Object(props), url, shell.version());

    let mut response = if ctx.headers().contains_key(X_INERTIA) {
        let page = page.for_request(ctx.headers());
        let headers = [
            (X_INERTIA, HeaderValue::from_static("true")),
            (CONTENT_TYPE, HeaderValue::from_static("application/json")),
        ];
        (headers, page.to_json()).into_response()
    } else {
        Html(shell.render(&page)).into_response()
    };
    let headers = response.headers_mut();
    headers.insert(VARY, HeaderValue::from_static("X-Inertia"));
    if flashed.is_some()
        && let Ok(cookie) = HeaderValue::try_from(clear_cookie())
    {
        headers.insert(SET_COOKIE, cookie);
    }
    response
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use serde_json::json;
    use tower::ServiceExt;

    use super::*;
    use crate::Router;

    #[derive(crate::Request, crate::Validate)]
    struct NewTodo {
        #[request(from = Body)]
        #[validate(min = 3)]
        title: String,
    }

    fn app() -> axum::Router {
        let mut router = Router::default();
        router
            .get("/todos", |ctx: Context| {
                ctx.page("Todos/Index", json!({ "todos": ["milk"], "count": 1 }))
            })
            .post("/todos", |ctx: Context| -> crate::Result<Response> {
                let todo: NewTodo = ctx.validate()?;
                Ok(redirect(&format!("/todos?added={}", todo.title.len())))
            })
            .patch("/todos/1", |_ctx: Context| {
                (StatusCode::FOUND, [(LOCATION, "/todos")]).into_response()
            });
        let shell = Shell::dev(&Ui::new(), "http://localhost:5173").unwrap();
        serve(router.into_inner(), shell)
    }

    async fn send(request: axum::http::request::Builder, body: &str) -> (Response, String) {
        let request = request.body(Body::from(body.to_owned())).unwrap();
        let response = app().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        (Response::from_parts(parts, Body::empty()), body)
    }

    fn header<'a>(response: &'a Response, name: &str) -> &'a str {
        response
            .headers()
            .get(name)
            .map_or("", |v| v.to_str().unwrap())
    }

    fn inertia(method: &str, uri: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("x-inertia", "true")
            .header("x-inertia-version", "dev")
    }

    #[tokio::test]
    async fn first_visit_gets_the_whole_document() {
        let (response, body) = send(Request::get("/todos?page=2"), "").await;
        assert_eq!(response.status(), 200);
        assert_eq!(header(&response, "vary"), "X-Inertia");
        assert!(body.starts_with("<!doctype html>"), "{body}");
        assert!(body.contains(r#""component":"Todos\/Index""#), "{body}");
        assert!(body.contains(r#""url":"\/todos?page=2""#), "{body}");
        assert!(body.contains(r#""errors":{}"#), "{body}");
    }

    #[tokio::test]
    async fn inertia_visits_get_json() {
        let request = inertia("GET", "/todos")
            .header("x-inertia-partial-component", "Todos/Index")
            .header("x-inertia-partial-data", "count");
        let (response, body) = send(request, "").await;
        assert_eq!(response.status(), 200);
        assert_eq!(header(&response, "x-inertia"), "true");
        let page: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(page["props"], json!({ "count": 1, "errors": {} }));
        assert_eq!(page["version"], "dev");
    }

    #[tokio::test]
    async fn outdated_clients_reload_the_page() {
        let request = Request::get("/todos?page=2")
            .header("x-inertia", "true")
            .header("x-inertia-version", "old");
        let (response, _) = send(request, "").await;
        assert_eq!(response.status(), 409);
        assert_eq!(header(&response, "x-inertia-location"), "/todos?page=2");
    }

    #[tokio::test]
    async fn redirects_after_put_patch_and_delete_use_303() {
        let (response, _) = send(inertia("PATCH", "/todos/1"), "").await;
        assert_eq!(response.status(), 303);
        assert_eq!(header(&response, "location"), "/todos");
    }

    #[tokio::test]
    async fn validation_errors_go_back_to_the_form() {
        let request = inertia("POST", "/todos")
            .header("content-type", "application/json")
            .header("referer", "http://localhost:3000/todos?page=2");
        let (response, _) = send(request, r#"{"title":"ab"}"#).await;
        assert_eq!(response.status(), 303);
        assert_eq!(header(&response, "location"), "/todos?page=2");
        let cookie = header(&response, "set-cookie")
            .split(';')
            .next()
            .unwrap()
            .to_owned();

        let request = inertia("GET", "/todos?page=2").header("cookie", cookie);
        let (response, body) = send(request, "").await;
        let page: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            page["props"]["errors"],
            json!({ "title": "must be at least 3 characters" })
        );
        assert!(header(&response, "set-cookie").contains("Max-Age=0"));
    }

    #[tokio::test]
    async fn api_clients_still_get_422() {
        let request = Request::post("/todos").header("content-type", "application/json");
        let (response, body) = send(request, r#"{"title":"ab"}"#).await;
        assert_eq!(response.status(), 422);
        assert!(body.contains("must be at least 3 characters"), "{body}");

        let request = Request::post("/todos").header("content-type", "application/json");
        let (response, _) = send(request, r#"{"title":"abc"}"#).await;
        assert_eq!(response.status(), 303);
        assert_eq!(header(&response, "location"), "/todos?added=3");
    }
}
