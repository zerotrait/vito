use http::HeaderMap;
use serde_json::{Value, json};

use crate::header::{
    X_INERTIA_PARTIAL_COMPONENT, X_INERTIA_PARTIAL_DATA, X_INERTIA_PARTIAL_EXCEPT,
};

/// A page: which component to show, and the props to give it.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    component: String,
    props: Value,
    url: String,
    version: String,
}

impl Page {
    /// `props` should be a JSON object; each of its fields is a prop of the component.
    pub fn new(
        component: impl Into<String>,
        props: Value,
        url: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        Self {
            component: component.into(),
            props,
            url: url.into(),
            version: version.into(),
        }
    }

    pub fn component(&self) -> &str {
        &self.component
    }

    pub fn props(&self) -> &Value {
        &self.props
    }

    /// Keeps only the props a partial reload asked for, if the request is one for
    /// this component. `errors` is always kept.
    pub fn for_request(mut self, headers: &HeaderMap) -> Self {
        let is_partial = headers
            .get(X_INERTIA_PARTIAL_COMPONENT)
            .is_some_and(|component| component == self.component.as_str());
        let Some(props) = self.props.as_object_mut().filter(|_| is_partial) else {
            return self;
        };
        if let Some(only) = list(headers, &X_INERTIA_PARTIAL_DATA) {
            props.retain(|key, _| key == "errors" || only.contains(&key.as_str()));
        }
        if let Some(except) = list(headers, &X_INERTIA_PARTIAL_EXCEPT) {
            props.retain(|key, _| key == "errors" || !except.contains(&key.as_str()));
        }
        self
    }

    /// The page object the Inertia client reads.
    pub fn to_json(&self) -> String {
        json!({
            "component": self.component,
            "props": self.props,
            "url": self.url,
            "version": self.version,
        })
        .to_string()
    }
}

/// A header of comma-separated names.
fn list<'a>(headers: &'a HeaderMap, name: &http::HeaderName) -> Option<Vec<&'a str>> {
    let value = headers.get(name)?.to_str().ok()?;
    Some(
        value
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        let props = json!({ "todos": [], "user": "al", "stats": 3, "errors": {} });
        Page::new("Todos/Index", props, "/todos?page=2", "v1")
    }

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect()
    }

    fn keys(page: &Page) -> Vec<&str> {
        page.props()
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect()
    }

    #[test]
    fn serializes_the_page_object() {
        let json: Value = serde_json::from_str(&page().to_json()).unwrap();
        assert_eq!(json["component"], "Todos/Index");
        assert_eq!(json["url"], "/todos?page=2");
        assert_eq!(json["version"], "v1");
        assert_eq!(json["props"]["user"], "al");
    }

    #[test]
    fn filters_props_for_partial_reloads() {
        let only = headers(&[
            ("x-inertia-partial-component", "Todos/Index"),
            ("x-inertia-partial-data", "todos, stats"),
        ]);
        assert_eq!(
            keys(&page().for_request(&only)),
            ["errors", "stats", "todos"]
        );

        let except = headers(&[
            ("x-inertia-partial-component", "Todos/Index"),
            ("x-inertia-partial-except", "todos"),
        ]);
        assert_eq!(
            keys(&page().for_request(&except)),
            ["errors", "stats", "user"]
        );

        let other = headers(&[
            ("x-inertia-partial-component", "Users/Show"),
            ("x-inertia-partial-data", "todos"),
        ]);
        assert_eq!(keys(&page().for_request(&other)).len(), 4);
    }
}
