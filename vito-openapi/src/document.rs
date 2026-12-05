use std::any::TypeId;
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::endpoint::Endpoint;
use crate::schema::Components;

/// Settings for the API docs. Pass it to `App::with_openapi`.
///
/// ```
/// use vito_openapi::OpenApi;
///
/// let openapi = OpenApi::new("Todo API", "1.0.0").description("Keeps track of things to do.");
/// ```
#[derive(Debug, Clone)]
pub struct OpenApi {
    title: String,
    version: String,
    description: Option<String>,
    docs_path: String,
    json_path: String,
}

/// A route of the application.
#[derive(Debug, Clone)]
pub struct Route {
    /// The HTTP method, such as `GET`.
    pub method: String,
    /// The path, such as `/todos/{id}`.
    pub path: String,
    /// The type of the handler function.
    pub handler: TypeId,
}

impl OpenApi {
    /// The title and version of your API, not of OpenAPI.
    pub fn new(title: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            version: version.into(),
            description: None,
            docs_path: "/docs".to_owned(),
            json_path: "/openapi.json".to_owned(),
        }
    }

    /// An introduction to the API. Can contain Markdown.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Where to serve the docs page. Defaults to `/docs`.
    pub fn with_docs_path(mut self, path: impl Into<String>) -> Self {
        self.docs_path = path.into();
        self
    }

    /// Where to serve the OpenAPI document. Defaults to `/openapi.json`.
    pub fn with_json_path(mut self, path: impl Into<String>) -> Self {
        self.json_path = path.into();
        self
    }

    pub fn docs_path(&self) -> &str {
        &self.docs_path
    }

    pub fn json_path(&self) -> &str {
        &self.json_path
    }

    /// The OpenAPI document. Routes whose handler has no `#[openapi]` are left out.
    pub fn document(&self, routes: &[Route]) -> Value {
        let endpoints: HashMap<TypeId, &Endpoint> = inventory::iter::<Endpoint>()
            .map(|endpoint| ((endpoint.handler)(), endpoint))
            .collect();
        let documented: Vec<(&Route, &Endpoint)> = routes
            .iter()
            .filter_map(|route| Some((route, *endpoints.get(&route.handler)?)))
            .collect();

        let mut uses: HashMap<&str, usize> = HashMap::new();
        for (_, endpoint) in &documented {
            *uses.entry(endpoint.name).or_default() += 1;
        }

        let mut components = Components::default();
        let mut paths = json!({});
        for (route, endpoint) in documented {
            // Operation ids must be unique, but functions in different modules can
            // share a name.
            let id = match uses[endpoint.name] {
                1 => endpoint.name.to_owned(),
                _ => operation_id(route),
            };
            // `{*rest}` matches several segments, which OpenAPI has no syntax for.
            let path = route.path.replace("{*", "{");
            let operation = endpoint.operation(&id, &path_params(&path), &mut components);
            paths[path][route.method.to_ascii_lowercase()] = operation;
        }

        let mut info = json!({ "title": self.title, "version": self.version });
        if let Some(description) = &self.description {
            info["description"] = description.as_str().into();
        }
        json!({
            "openapi": "3.1.0",
            "info": info,
            "paths": paths,
            "components": components.into_json(),
        })
    }

    /// The docs page, which shows the document with [Scalar](https://scalar.com).
    pub fn docs_html(&self) -> String {
        include_str!("docs.html")
            .replace("{{json_path}}", &escape_html(&self.json_path))
            .replace("{{title}}", &escape_html(&self.title))
    }
}

/// The names in braces: `id` in `/todos/{id}`.
fn path_params(path: &str) -> Vec<&str> {
    path.split('{')
        .skip(1)
        .filter_map(|rest| Some(rest.split_once('}')?.0))
        .collect()
}

/// `GET /todos/{id}` becomes `get_todos_id`.
fn operation_id(route: &Route) -> String {
    let path = route.path.split(|c: char| !c.is_ascii_alphanumeric());
    std::iter::once(route.method.to_ascii_lowercase().as_str())
        .chain(path.filter(|part| !part.is_empty()))
        .collect::<Vec<_>>()
        .join("_")
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_path_params() {
        assert_eq!(path_params("/todos"), [""; 0]);
        assert_eq!(
            path_params("/users/{user_id}/todos/{id}"),
            ["user_id", "id"]
        );
    }

    #[test]
    fn docs_page_escapes_settings() {
        let html = OpenApi::new("<Todo> & \"co\"", "1")
            .with_json_path("/api.json")
            .docs_html();
        assert!(html.contains("<title>&lt;Todo&gt; &amp; &quot;co&quot;</title>"));
        assert!(html.contains("data-url=\"/api.json\""));
    }
}
