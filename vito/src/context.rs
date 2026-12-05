use std::cell::OnceCell;
use std::str::FromStr;

use axum::body::{Body, Bytes};
use axum::extract::{FromRequest, FromRequestParts, RawPathParams, Request as HttpRequest};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use serde_json::Value;

use crate::{Error, Request, Validate};

/// The incoming request, passed to every handler.
pub struct Context {
    request: HttpRequest,
    params: Vec<(String, String)>,
    /// The body, if it was sent as JSON. Parsed into `json` when first needed.
    json_body: Bytes,
    json: OnceCell<Result<Value, serde_json::Error>>,
}

impl Context {
    /// Collects what handlers need from a request. JSON bodies are read here, so that
    /// [`Context::validate`] does not have to be async. Other bodies are left alone.
    pub(crate) async fn read(request: HttpRequest) -> Result<Self, Error> {
        let (mut parts, mut body) = request.into_parts();

        // Only fails if a parameter is not UTF-8, or if there is no route (in tests).
        let params = match RawPathParams::from_request_parts(&mut parts, &()).await {
            Ok(params) => params
                .iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            Err(err) if err.status().is_client_error() => {
                return Err(Error::new(err.status(), "The URL is invalid."));
            }
            Err(_) => Vec::new(),
        };

        let mut json_body = Bytes::new();
        if is_json(&parts.headers) {
            // Applies axum's default size limit of 2 MB.
            json_body = Bytes::from_request(HttpRequest::new(body), &())
                .await
                .map_err(|err| match err.status() {
                    StatusCode::PAYLOAD_TOO_LARGE => {
                        Error::new(err.status(), "The request body is too large.")
                    }
                    status => Error::new(status, "The request body could not be read."),
                })?;
            body = Body::from(json_body.clone());
        }

        Ok(Self {
            request: HttpRequest::from_parts(parts, body),
            params,
            json_body,
            json: OnceCell::new(),
        })
    }

    pub fn method(&self) -> &Method {
        self.request.method()
    }

    pub fn uri(&self) -> &Uri {
        self.request.uri()
    }

    pub fn headers(&self) -> &HeaderMap {
        self.request.headers()
    }

    /// Reads a path parameter, such as `id` in the route `/todos/{id}`.
    ///
    /// A value that cannot be read as `T` is a `404`, since nothing exists at that URL.
    pub fn param<T: FromStr>(&self, name: &str) -> Result<T, Error> {
        let (_, value) = self
            .params
            .iter()
            .find(|(key, _)| key == name)
            .ok_or_else(|| Error::internal(format!("the route has no `{{{name}}}` parameter")))?;
        value.parse().map_err(|_| Error::not_found())
    }

    /// Reads `T` from the request and checks its validation rules.
    ///
    /// On failure, the error lists every problem at once and, returned from a
    /// handler with `?`, becomes a `422` JSON response. A body that is sent as JSON
    /// but cannot be parsed is a `400`.
    pub fn validate<T: Request + Validate>(&self) -> Result<T, Error> {
        if self.json().is_err() {
            return Err(Error::new(
                StatusCode::BAD_REQUEST,
                "The request body is not valid JSON.",
            ));
        }
        let value = T::from_context(self)?;
        value.validate()?;
        Ok(value)
    }

    /// The database.
    ///
    /// # Panics
    ///
    /// If the application was not set up with
    /// [`App::with_database`](crate::App::with_database).
    #[cfg(feature = "db")]
    pub fn db(&self) -> &vito_db::Database {
        self.request
            .extensions()
            .get()
            .expect("no database: call `App::with_database()` to use `ctx.db()`")
    }

    /// Shows a page of the frontend: the Svelte component `component`, in
    /// `frontend/src/pages/{component}.svelte` by convention, with `props`.
    ///
    /// `props` must serialize to a JSON object, such as a struct with
    /// `#[derive(Serialize)]`; each field becomes a prop. The page also gets an
    /// `errors` prop: the validation errors of the form submitted just before, or `{}`.
    ///
    /// The first visit gets a whole HTML document; later visits, made by the
    /// Inertia client, get JSON.
    ///
    /// ```ignore
    /// #[derive(Serialize)]
    /// struct TodosPage { todos: Vec<Todo> }
    ///
    /// router.get("/todos", |ctx: Context| async move {
    ///     let todos = load_todos().await;
    ///     ctx.page("Todos/Index", TodosPage { todos })
    /// });
    /// ```
    ///
    /// # Panics
    ///
    /// If the application was not set up with [`App::with_ui`](crate::App::with_ui).
    #[cfg(feature = "ui")]
    pub fn page(&self, component: &str, props: impl serde::Serialize) -> axum::response::Response {
        crate::ui::render(self, component, props)
    }

    /// Gives up the context and returns the underlying request, including its body.
    pub fn into_request(self) -> HttpRequest {
        self.request
    }

    #[cfg(feature = "ui")]
    pub(crate) fn extensions(&self) -> &axum::http::Extensions {
        self.request.extensions()
    }

    /// The JSON body, or `None` if there is none.
    pub(crate) fn json(&self) -> Result<Option<&Value>, &serde_json::Error> {
        if self.json_body.is_empty() {
            return Ok(None);
        }
        self.json
            .get_or_init(|| serde_json::from_slice(&self.json_body))
            .as_ref()
            .map(Some)
    }
}

/// Whether the content type is `application/json` or ends in `+json`.
fn is_json(headers: &HeaderMap) -> bool {
    let Some(value) = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let mime = value.split(';').next().unwrap_or_default().trim();
    let mime = mime.to_ascii_lowercase();
    mime == "application/json" || (mime.starts_with("application/") && mime.ends_with("+json"))
}
