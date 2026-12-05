//! Tests for the `openapi` feature, across vito, vito-macros and vito-openapi.

use axum::body::{Body, to_bytes};
use axum::extract::Request as HttpRequest;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::openapi::utoipa;
use crate::{
    Context, IntoResponse, Json, OpenApi, Request, RequestSchema, Result, Router, StatusCode,
    Validate, openapi,
};

#[derive(serde::Serialize, utoipa::ToSchema)]
struct Item {
    id: i64,
    kind: Kind,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
enum Kind {
    Small,
}

#[derive(Request, RequestSchema, Validate)]
#[allow(dead_code)]
struct SaveItem {
    /// Shown in lists.
    #[request(from = Body)]
    #[validate(min = 1, max = 200)]
    title: String,
    #[request(from = Body, name = "dueIn")]
    #[validate(max = 30)]
    due_in: Option<i64>,
    #[request(from = Body, default = "low")]
    priority: String,
    #[request(from = Body)]
    #[validate(max = 3)]
    tags: Option<Vec<String>>,
    /// Checks the request without saving.
    #[request(from = Query, default = "false")]
    dry_run: bool,
    #[request(from = Query)]
    #[validate(min = 0.5)]
    weight: Option<f64>,
    #[request(from = Header)]
    api_key: String,
}

/// Lists
/// items.
///
/// Newest first.
#[openapi(tag = "Items")]
async fn list(_ctx: Context) -> Json<Vec<Item>> {
    Json(vec![])
}

#[openapi(status = 201, errors(409))]
async fn save(ctx: Context) -> Result<(StatusCode, Json<Item>)> {
    let id: i64 = ctx.param("id")?;
    let _data: SaveItem = ctx.validate()?;
    let kind = Kind::Small;
    Ok((StatusCode::CREATED, Json(Item { id, kind })))
}

#[openapi]
fn name(ctx: Context) -> Result<String> {
    Ok(format!("{}{}", ctx.param::<u8>("id")?, read_slug(&ctx)?))
}

fn read_slug(ctx: &Context) -> Result<String> {
    ctx.param("slug")
}

#[openapi(request = SaveItem, response = Item, params(id = bool))]
#[deprecated]
async fn custom(_ctx: Context) -> impl IntoResponse {
    "custom"
}

mod other {
    use super::*;

    #[openapi(status = 204)]
    pub async fn list(_ctx: Context) -> StatusCode {
        StatusCode::NO_CONTENT
    }
}

#[allow(deprecated)]
fn router() -> Router {
    let mut router = Router::default();
    router
        .get("/items", list)
        .put("/items/{id}", save)
        .get("/items/{id}/{*slug}", name)
        .post("/custom/{id}", custom)
        .delete("/items", other::list)
        .get("/hidden", |_ctx: Context| "hidden");
    router
}

async fn get(router: Router, uri: &str) -> (String, String) {
    let request = HttpRequest::get(uri).body(Body::empty()).unwrap();
    let response = router.into_inner().oneshot(request).await.unwrap();
    assert_eq!(response.status(), 200, "{uri}");
    let content_type = response.headers()["content-type"].to_str().unwrap().into();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (content_type, String::from_utf8(body.to_vec()).unwrap())
}

async fn document() -> Value {
    let router = router().with_docs(&OpenApi::new("Items", "1.2.3").description("Hi"));
    let (content_type, body) = get(router, "/openapi.json").await;
    assert_eq!(content_type, "application/json");
    serde_json::from_str(&body).unwrap()
}

fn keys(value: &Value) -> Vec<&String> {
    value.as_object().unwrap().keys().collect()
}

#[tokio::test]
async fn serves_the_docs_page() {
    let (content_type, html) = get(router().with_docs(&OpenApi::new("Items", "1")), "/docs").await;
    assert!(content_type.starts_with("text/html"));
    assert!(html.contains("data-url=\"/openapi.json\""));

    let openapi = OpenApi::new("Items", "1")
        .with_docs_path("/api/docs")
        .with_json_path("/api/spec.json");
    let (_, html) = get(router().with_docs(&openapi), "/api/docs").await;
    assert!(html.contains("data-url=\"/api/spec.json\""));
    get(router().with_docs(&openapi), "/api/spec.json").await;
}

#[tokio::test]
async fn lists_documented_routes() {
    let doc = document().await;
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(
        doc["info"],
        json!({ "title": "Items", "version": "1.2.3", "description": "Hi" })
    );
    assert_eq!(
        keys(&doc["paths"]),
        [
            "/custom/{id}",
            "/items",
            "/items/{id}",
            "/items/{id}/{slug}"
        ]
    );
    assert_eq!(
        doc["paths"]["/items"],
        json!({
            "get": {
                "operationId": "get_items",
                "summary": "Lists items.",
                "description": "Newest first.",
                "tags": ["Items"],
                "responses": { "200": {
                    "description": "OK",
                    "content": { "application/json": { "schema": {
                        "type": "array",
                        "items": { "$ref": "#/components/schemas/Item" },
                    } } },
                } },
            },
            "delete": {
                "operationId": "delete_items",
                "responses": { "204": { "description": "No Content" } },
            },
        })
    );
    assert_eq!(
        keys(&doc["components"]["schemas"]),
        ["ErrorResponse", "Item", "Kind", "SaveItem"]
    );
}

#[tokio::test]
async fn describes_requests() {
    let doc = document().await;
    let save = &doc["paths"]["/items/{id}"]["put"];
    assert_eq!(save["operationId"], "save");
    assert_eq!(
        keys(&save["responses"]),
        ["201", "400", "404", "409", "422"]
    );
    assert_eq!(
        save["responses"]["201"]["content"]["application/json"]["schema"],
        json!({ "$ref": "#/components/schemas/Item" })
    );
    assert_eq!(
        save["parameters"],
        json!([
            {
                "name": "id", "in": "path", "required": true,
                "schema": { "type": "integer", "format": "int64" },
            },
            {
                "name": "dry_run", "in": "query", "required": false,
                "description": "Checks the request without saving.",
                "schema": { "type": "boolean", "default": false },
            },
            {
                "name": "weight", "in": "query", "required": false,
                "schema": { "type": "number", "format": "double", "minimum": 0.5 },
            },
            {
                "name": "api-key", "in": "header", "required": true,
                "schema": { "type": "string" },
            },
        ])
    );
    assert_eq!(
        save["requestBody"],
        json!({
            "required": true,
            "content": { "application/json": {
                "schema": { "$ref": "#/components/schemas/SaveItem" },
            } },
        })
    );
    assert_eq!(
        doc["components"]["schemas"]["SaveItem"],
        json!({
            "type": "object",
            "required": ["title"],
            "properties": {
                "title": {
                    "type": "string", "minLength": 1, "maxLength": 200,
                    "description": "Shown in lists.",
                },
                "dueIn": { "type": ["integer", "null"], "format": "int64", "maximum": 30 },
                "priority": { "type": "string", "default": "low" },
                "tags": {
                    "type": ["array", "null"], "items": { "type": "string" }, "maxItems": 3,
                },
            },
        })
    );
}

#[tokio::test]
async fn reads_turbofish_types_and_falls_back_to_strings() {
    let doc = document().await;
    let name = &doc["paths"]["/items/{id}/{slug}"]["get"];
    assert_eq!(name["parameters"][0]["schema"]["type"], "integer");
    assert_eq!(
        name["parameters"][1],
        json!({ "name": "slug", "in": "path", "required": true, "schema": { "type": "string" } })
    );
    assert_eq!(keys(&name["responses"]), ["200", "404"]);
    assert!(name["responses"]["200"]["content"]["text/plain"].is_object());
}

#[tokio::test]
async fn options_replace_what_the_function_shows() {
    let doc = document().await;
    let custom = &doc["paths"]["/custom/{id}"]["post"];
    assert_eq!(custom["deprecated"], true);
    assert_eq!(custom["parameters"][0]["schema"]["type"], "boolean");
    assert!(custom["requestBody"].is_object());
    assert_eq!(keys(&custom["responses"]), ["200"]);
    assert_eq!(
        custom["responses"]["200"]["content"]["application/json"]["schema"],
        json!({ "$ref": "#/components/schemas/Item" })
    );
}
