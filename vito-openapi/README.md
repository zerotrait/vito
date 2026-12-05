# vito-openapi

API docs for the [Vito](https://github.com/zerotrait/vito) web framework: an OpenAPI
document generated from your handlers, and a docs page that shows it with
[Scalar](https://scalar.com). Schemas are built on
[utoipa](https://github.com/juhaku/utoipa).

**Don't depend on this crate directly.** Turn on the `openapi` feature of `vito`:

```toml
[dependencies]
vito = { version = "0.1", features = ["openapi"] }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["full"] }
```

```rust,ignore
use vito::openapi::utoipa;
use vito::{App, Context, Json, OpenApi, Request, RequestSchema, Result, StatusCode, Validate, openapi};

#[derive(serde::Serialize, utoipa::ToSchema)]
struct Todo {
    id: i64,
    title: String,
}

#[derive(Request, RequestSchema, Validate)]
struct CreateTodo {
    /// What to do.
    #[request(from = Body)]
    #[validate(min = 1, max = 200)]
    title: String,
}

/// Creates a todo.
#[openapi(status = 201)]
async fn create(ctx: Context) -> Result<(StatusCode, Json<Todo>)> {
    let data: CreateTodo = ctx.validate()?;
    Ok((StatusCode::CREATED, Json(Todo { id: 1, title: data.title })))
}

#[tokio::main]
async fn main() {
    let app = App::new()
        .with_openapi(OpenApi::new("Todo API", "1.0.0"))
        .with_router(|router| {
            router.post("/todos", create);
        });

    app.run().await.unwrap();
}
```

The docs are at `/docs` and the OpenAPI 3.1 document is at `/openapi.json`. Both are
public, like any other route. The docs page loads Scalar from the jsDelivr CDN, so
it needs internet access.

## Types

| Type                     | Derive                                                    |
| ------------------------ | --------------------------------------------------------- |
| Returned in `Json<T>`    | `utoipa::ToSchema`, with `use vito::openapi::utoipa;` in scope |
| Read by `ctx.validate()` | `RequestSchema`, next to `Request` and `Validate`         |

`ToSchema` follows serde attributes such as `rename`. See the
[utoipa docs](https://docs.rs/utoipa/latest/utoipa/derive.ToSchema.html) for its
options. `RequestSchema` follows the `#[request(...)]` and `#[validate(...)]` options.
Both use doc comments as descriptions.

Types are listed by name, so two types with the same name in different modules
overwrite each other. Rename one, or use `#[schema(as = OtherName)]` with `ToSchema`.

To use chrono or uuid types, add `vito-openapi` with the `chrono` or `uuid` feature.

## Handlers

`#[openapi]` goes on a function, not on a closure or a method. Routes whose handler
does not have it are left out of the docs. It reads:

| From                                | In the docs                                            |
| ----------------------------------- | ------------------------------------------------------ |
| The router                          | Method and path                                        |
| The doc comment                     | First paragraph: summary. The rest: description        |
| `let id: i64 = ctx.param("id")?`    | Type of the path parameter. Without a type: a string   |
| `let data: T = ctx.validate()?`     | Query parameters, headers and JSON body                |
| The return type                     | `Json<T>` or text                                      |
| `Result`                            | `404` with path parameters, `422` with `validate()`, and `400` with a JSON body |

`ctx.param::<i64>("id")` and `ctx.validate::<T>()` work too. Calls in other functions
are not seen.

Use options for what the function does not show:

| Option             | Description                                                              |
| ------------------ | ------------------------------------------------------------------------ |
| `status = 201`     | Status on success. Defaults to `200`. Required if the return type contains a `StatusCode` |
| `errors(403, 409)` | More error statuses                                                      |
| `tag = "Todos"`    | Group the endpoint is listed in                                          |
| `request = T`      | Request struct, if `validate()` is called elsewhere                      |
| `params(id = i64)` | Types of path parameters, if `param()` is called elsewhere               |
| `response = T`     | Type of the JSON body, for return types such as `impl IntoResponse`      |

## Settings

```rust
use vito_openapi::OpenApi;

let openapi = OpenApi::new("Todo API", "1.0.0")
    .description("Keeps track of **things to do**.")
    .with_docs_path("/api/docs")
    .with_json_path("/api/openapi.json");
```

## License

MIT
