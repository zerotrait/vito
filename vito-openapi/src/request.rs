use serde_json::{Map, Value, json};

use crate::schema::{Components, SchemaFn};

/// Describes a request struct in the API docs. Implement it with
/// `#[derive(RequestSchema)]`, next to `Request` and `Validate`.
///
/// It reads the `#[request(...)]` and `#[validate(...)]` options and the doc comments
/// of the fields. Field types must implement [`utoipa::ToSchema`].
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be described in the API docs",
    note = "add `#[derive(vito::RequestSchema)]` to `{Self}`"
)]
pub trait RequestSchema {
    #[doc(hidden)]
    fn describe(components: &mut Components) -> RequestParts;
}

pub enum Location {
    Query,
    Header,
    Body,
}

/// One field of a request struct.
pub struct Field {
    pub location: Location,
    pub name: &'static str,
    pub description: &'static str,
    pub required: bool,
    /// The text of the default value.
    pub default: Option<&'static str>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub schema: SchemaFn,
}

/// A request struct, split into the parts of an OpenAPI operation.
pub struct RequestParts {
    pub parameters: Vec<Value>,
    pub body: Option<Value>,
}

impl RequestParts {
    pub fn new(name: &str, fields: &[Field], components: &mut Components) -> Self {
        let mut parameters = Vec::new();
        let mut properties = Map::new();
        let mut required = Vec::new();

        for field in fields {
            let mut schema = (field.schema)(components);
            add_rules(&mut schema, field);

            let location = match field.location {
                Location::Query => "query",
                Location::Header => "header",
                Location::Body => {
                    if !field.description.is_empty() {
                        schema["description"] = field.description.into();
                    }
                    if field.required {
                        required.push(field.name);
                    }
                    properties.insert(field.name.to_owned(), schema);
                    continue;
                }
            };
            let mut parameter = json!({
                "name": field.name,
                "in": location,
                "required": field.required,
                "schema": schema,
            });
            if !field.description.is_empty() {
                parameter["description"] = field.description.into();
            }
            parameters.push(parameter);
        }

        let body = (!properties.is_empty()).then(|| {
            let body_required = !required.is_empty();
            let mut schema = json!({ "type": "object", "properties": properties });
            if body_required {
                schema["required"] = json!(required);
            }
            json!({
                "required": body_required,
                "content": { "application/json": { "schema": components.add(name, schema) } },
            })
        });
        Self { parameters, body }
    }
}

/// Adds the default value and the `min` and `max` rules to the schema of a field.
fn add_rules(schema: &mut Value, field: &Field) {
    // An `Option` in the body has two types, such as `["string", "null"]`.
    let kind = match &schema["type"] {
        Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null"),
        kind => Some(kind),
    };
    let kind = kind.and_then(Value::as_str).unwrap_or_default().to_owned();

    if let Some(default) = field.default {
        schema["default"] = match kind.as_str() {
            "string" => default.into(),
            _ => serde_json::from_str(default).unwrap_or_else(|_| default.into()),
        };
    }

    let (min, max) = match kind.as_str() {
        "string" => ("minLength", "maxLength"),
        "array" => ("minItems", "maxItems"),
        "integer" | "number" => ("minimum", "maximum"),
        _ => return,
    };
    for (rule, bound) in [(min, field.min), (max, field.max)] {
        if let Some(bound) = bound {
            schema[rule] = number(bound);
        }
    }
}

/// Writes `1.0` as `1`, since lengths must be whole numbers.
fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < i64::MAX as f64 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}
