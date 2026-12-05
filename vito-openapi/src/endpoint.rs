use std::any::TypeId;
use std::collections::BTreeSet;

use http::StatusCode;
use serde_json::{Map, Value, json};

use crate::request::RequestParts;
use crate::schema::{Components, SchemaFn};

/// What `#[openapi]` knows about a handler.
pub struct Endpoint {
    /// Every function has its own type, so this tells which routes use the handler.
    pub handler: fn() -> TypeId,
    pub name: &'static str,
    /// The doc comment.
    pub description: &'static str,
    pub deprecated: bool,
    pub tag: Option<&'static str>,
    pub params: &'static [(&'static str, SchemaFn)],
    pub request: Option<fn(&mut Components) -> RequestParts>,
    pub status: u16,
    pub response: Body,
    /// Whether the handler can return a `vito::Error`.
    pub fallible: bool,
    /// Error statuses, on top of the ones that follow from the request.
    pub errors: &'static [u16],
}

inventory::collect!(Endpoint);

pub enum Body {
    None,
    Text,
    Json(SchemaFn),
}

pub fn type_id_of<T: 'static>(_: &T) -> TypeId {
    TypeId::of::<T>()
}

impl Endpoint {
    /// The OpenAPI operation for a route with these path parameters.
    pub fn operation(&self, id: &str, path_params: &[&str], components: &mut Components) -> Value {
        let mut operation = json!({ "operationId": id });

        let (summary, details) = split_docs(self.description);
        if !summary.is_empty() {
            operation["summary"] = summary.into();
        }
        if !details.is_empty() {
            operation["description"] = details.into();
        }
        if self.deprecated {
            operation["deprecated"] = true.into();
        }
        if let Some(tag) = self.tag {
            operation["tags"] = json!([tag]);
        }

        let mut errors: BTreeSet<u16> = self.errors.iter().copied().collect();
        let mut parameters: Vec<Value> = path_params
            .iter()
            .map(|name| {
                let schema = match self.params.iter().find(|(param, _)| param == name) {
                    Some((_, schema)) => schema(components),
                    None => json!({ "type": "string" }),
                };
                json!({ "name": name, "in": "path", "required": true, "schema": schema })
            })
            .collect();
        if self.fallible && !path_params.is_empty() {
            errors.insert(404);
        }

        if let Some(describe) = self.request {
            let request = describe(components);
            parameters.extend(request.parameters);
            if self.fallible {
                errors.insert(422);
            }
            if let Some(body) = request.body {
                operation["requestBody"] = body;
                if self.fallible {
                    errors.insert(400);
                }
            }
        }
        if !parameters.is_empty() {
            operation["parameters"] = parameters.into();
        }

        let mut responses = Map::new();
        for status in errors {
            let content = json!({ "application/json": { "schema": components.error() } });
            responses.insert(status.to_string(), response(status, Some(content)));
        }
        let content = match self.response {
            Body::None => None,
            Body::Text => Some(json!({ "text/plain": { "schema": { "type": "string" } } })),
            Body::Json(schema) => {
                Some(json!({ "application/json": { "schema": schema(components) } }))
            }
        };
        responses.insert(self.status.to_string(), response(self.status, content));
        operation["responses"] = responses.into();

        operation
    }
}

fn response(status: u16, content: Option<Value>) -> Value {
    let reason = StatusCode::from_u16(status)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or("Response");
    let mut response = json!({ "description": reason });
    if let Some(content) = content {
        response["content"] = content;
    }
    response
}

/// Splits a doc comment into its first paragraph, on one line, and the rest.
fn split_docs(docs: &str) -> (String, &str) {
    let (summary, details) = docs.split_once("\n\n").unwrap_or((docs, ""));
    (summary.replace('\n', " "), details.trim())
}
