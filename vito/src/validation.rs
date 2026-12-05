use std::collections::BTreeMap;

use serde::Serialize;

use crate::Context;

/// A type built from parts of a request: query parameters, headers or a JSON body.
///
/// Implement it with `#[derive(Request)]` and read it with [`Context::validate`].
///
/// ```ignore
/// #[derive(Request)]
/// struct Search {
///     #[request(from = Query)]
///     q: String,
///     #[request(from = Query, default = "1")]
///     page: u32,
///     #[request(from = Header, name = "x-api-key")]
///     api_key: Option<String>,
/// }
/// ```
///
/// Field options:
/// - `from`: where the value comes from: `Query`, `Header` or `Body`. `Body` reads a
///   field of a JSON object sent with `Content-Type: application/json`.
/// - `name`: the name in the request. Defaults to the field name;
///   for headers, underscores become dashes (`api_key` → `api-key`).
/// - `default`: used when the value is missing.
///
/// A field is required unless it is an `Option` or has a `default`.
/// Its type can be anything that implements [`FromStr`](std::str::FromStr), or for
/// `Body`, serde's `Deserialize`. A `null` in the body counts as missing.
pub trait Request: Sized {
    fn from_context(ctx: &Context) -> Result<Self, ValidationErrors>;
}

/// Rules a value must meet. Implement it with `#[derive(Validate)]`.
///
/// ```ignore
/// #[derive(Validate)]
/// struct Signup {
///     #[validate(min = 3, max = 50)]
///     name: String,
///     #[validate(min = 18)]
///     age: u32,
/// }
/// ```
///
/// Rules:
/// - `min`, `max`: for strings, the number of characters; for `Vec`s, the number
///   of items; for numbers, the value itself. Both ends are inclusive.
///   An `Option` that is `None` passes.
pub trait Validate {
    fn validate(&self) -> Result<(), ValidationErrors>;
}

/// Error messages grouped by field name.
///
/// Serializes as `{"name": ["must be at least 3 characters"]}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ValidationErrors(BTreeMap<String, Vec<String>>);

impl ValidationErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.0.entry(field.into()).or_default().push(message.into());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The messages for one field.
    pub fn field(&self, field: &str) -> &[String] {
        self.0.get(field).map_or(&[], Vec::as_slice)
    }

    /// `Ok(())` if there are no errors, `Err(self)` otherwise.
    pub fn into_result(self) -> Result<(), Self> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::extract::Request as HttpRequest;

    use crate::{Context, Request, Validate};

    #[derive(Debug, Request, Validate)]
    struct Search {
        #[request(from = Query)]
        #[validate(min = 1)]
        q: String,
        #[request(from = Query, default = 1)]
        #[validate(min = 1, max = 100)]
        page: u32,
        #[request(from = Query)]
        #[validate(max = 5)]
        tag: Option<String>,
        #[request(from = Header, name = "x-api-key")]
        api_key: String,
        #[request(from = Header)]
        user_agent: Option<String>,
    }

    async fn ctx(uri: &str, headers: &[(&str, &str)]) -> Context {
        let mut builder = HttpRequest::builder().uri(uri);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        Context::read(builder.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn reads_values_defaults_and_options() {
        let search: Search = ctx(
            "/?q=rust%20web",
            &[("x-api-key", "k"), ("user-agent", "curl")],
        )
        .await
        .validate()
        .unwrap();
        assert_eq!(search.q, "rust web");
        assert_eq!(search.page, 1);
        assert_eq!(search.tag, None);
        assert_eq!(search.api_key, "k");
        assert_eq!(search.user_agent.as_deref(), Some("curl"));
    }

    #[tokio::test]
    async fn reports_every_missing_or_unparsable_field() {
        let err = ctx("/?page=abc", &[])
            .await
            .validate::<Search>()
            .unwrap_err();
        assert_eq!(err.status(), 422);
        let errors = err.validation_errors().unwrap();
        assert_eq!(errors.field("q"), ["is required"]);
        assert_eq!(errors.field("page"), ["has an invalid value"]);
        assert_eq!(errors.field("api_key"), ["is required"]);
    }

    #[tokio::test]
    async fn checks_rules_on_numbers_strings_and_options() {
        let err = ctx("/?q=&page=101&tag=toolong", &[("x-api-key", "k")])
            .await
            .validate::<Search>()
            .unwrap_err();
        let errors = err.validation_errors().unwrap();
        assert_eq!(errors.field("q"), ["must be at least 1 character"]);
        assert_eq!(errors.field("page"), ["must be at most 100"]);
        assert_eq!(errors.field("tag"), ["must be at most 5 characters"]);
    }

    #[derive(Debug, Request, Validate)]
    struct NewTodo {
        #[request(from = Body)]
        #[validate(min = 1, max = 5)]
        title: String,
        #[request(from = Body, default = false)]
        done: bool,
        #[request(from = Body, default = "low")]
        priority: String,
        #[request(from = Body, name = "dueIn")]
        due_in: Option<i64>,
        #[request(from = Body, default = -1)]
        position: i64,
    }

    async fn todo(content_type: &str, body: &'static str) -> crate::Result<NewTodo> {
        let request = HttpRequest::builder()
            .header("content-type", content_type)
            .body(Body::from(body))
            .unwrap();
        Context::read(request).await?.validate()
    }

    #[tokio::test]
    async fn reads_json_bodies() {
        let full = r#"{"title": "Milk", "done": true, "priority": "high", "dueIn": 5000000000, "position": 2}"#;
        let todo_full = todo("application/json; charset=utf-8", full).await.unwrap();
        assert_eq!(todo_full.title, "Milk");
        assert!(todo_full.done);
        assert_eq!(todo_full.priority, "high");
        assert_eq!(todo_full.due_in, Some(5_000_000_000));
        assert_eq!(todo_full.position, 2);

        let minimal = todo("application/json", r#"{"title": "Milk", "dueIn": null}"#)
            .await
            .unwrap();
        assert!(!minimal.done);
        assert_eq!(minimal.priority, "low");
        assert_eq!(minimal.due_in, None);
        assert_eq!(minimal.position, -1);
    }

    #[tokio::test]
    async fn reports_problems_in_json_bodies() {
        let err = todo(
            "application/json",
            r#"{"title": "Too long", "done": "yes"}"#,
        )
        .await
        .unwrap_err();
        assert_eq!(err.status(), 422);
        assert_eq!(
            err.validation_errors().unwrap().field("done"),
            ["has an invalid value"]
        );

        let err = todo("application/json", r#"{"title": "Too long"}"#)
            .await
            .unwrap_err();
        assert_eq!(
            err.validation_errors().unwrap().field("title"),
            ["must be at most 5 characters"]
        );

        for (content_type, body) in [
            ("application/json", ""),
            ("application/json", "[]"),
            ("application/json", r#"{"title": null}"#),
            ("text/plain", r#"{"title": "Milk"}"#),
        ] {
            let err = todo(content_type, body).await.unwrap_err();
            assert_eq!(
                err.validation_errors().unwrap().field("title"),
                ["is required"],
                "{body}"
            );
        }

        assert_eq!(
            todo("application/json", "{oops")
                .await
                .unwrap_err()
                .status(),
            400
        );
    }
}
