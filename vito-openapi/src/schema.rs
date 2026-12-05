use std::collections::BTreeMap;

use serde_json::{Value, json};
use utoipa::ToSchema;

/// Named schemas that the rest of the document refers to.
#[derive(Default)]
pub struct Components(BTreeMap<String, Value>);

/// Writes the schema of one type, adding the types it refers to to the components.
pub type SchemaFn = fn(&mut Components) -> Value;

const ERROR: &str = "ErrorResponse";

impl Components {
    /// Adds a schema and returns a reference to it.
    pub fn add(&mut self, name: &str, schema: Value) -> Value {
        self.0.insert(name.to_owned(), schema);
        json!({ "$ref": format!("#/components/schemas/{name}") })
    }

    /// The JSON that `vito::Error` becomes.
    pub fn error(&mut self) -> Value {
        self.add(
            ERROR,
            json!({
                "type": "object",
                "required": ["message"],
                "properties": {
                    "message": { "type": "string" },
                    "errors": {
                        "type": "object",
                        "description": "What is wrong with each field, if the request is invalid.",
                        "additionalProperties": { "type": "array", "items": { "type": "string" } },
                    },
                },
            }),
        )
    }

    pub fn into_json(self) -> Value {
        json!({ "schemas": self.0 })
    }
}

/// The `SchemaFn` of `T`.
pub fn schema<T: ToSchema>(components: &mut Components) -> Value {
    let mut named = Vec::new();
    T::schemas(&mut named);
    for (name, schema) in named {
        components.add(&name, to_json(schema));
    }
    to_json(T::schema())
}

fn to_json(schema: utoipa::openapi::RefOr<utoipa::openapi::Schema>) -> Value {
    serde_json::to_value(schema).expect("schemas can be written as JSON")
}
