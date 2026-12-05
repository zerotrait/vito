# Vito

A small, friendly web framework for Rust, built on [axum](https://github.com/tokio-rs/axum).

```rust
use vito::{App, Context};

#[tokio::main]
async fn main() {
    let app = App::new()
        // Load .env file with default values as fallback
        .configure()
        .with_router(|router| {
            router.get("/", |_ctx: Context| "Hello, World!");
        });

    // Running on http://0.0.0.0:3000 by default
    app.run().await.unwrap();
}
```

## Installation

Add Vito to your `Cargo.toml`, together with Tokio:

```toml
[dependencies]
vito = "0.1"
tokio = { version = "1", features = ["full"] }
```

## Routing

`with_router` gives you a router to add routes to. Routes can be chained, and
`with_router` can be called more than once.

```rust
App::new().with_router(|router| {
    router
        .get("/", |_ctx: Context| "home")
        .post("/items", |_ctx: Context| "created")
        .delete("/items", |_ctx: Context| "deleted");
});
```

Available methods: `get`, `post`, `put`, `patch`, `delete`.

## Handlers

A handler takes a `Context` and returns anything that implements
`IntoResponse`, such as a string or a status code. It can be a plain closure or
an async one:

```rust
router.get("/sync", |_ctx: Context| "plain");
router.get("/async", |_ctx: Context| async { "async" });
```

`Context` gives access to the request:

| Method           | Returns                                         |
| ---------------- | ----------------------------------------------- |
| `method()`       | the HTTP method                                 |
| `param("id")?`   | a path parameter, see below                     |
| `validate()?`    | a checked struct, see [Validation](#validation) |
| `db()`           | the database, see [Database](#database)         |
| `uri()`          | the request URI                                 |
| `headers()`      | the request headers                             |
| `into_request()` | the whole request, including its body           |

Path parameters go in braces. A value of the wrong type returns a `404`:

```rust
router.get("/todos/{id}", |ctx: Context| -> vito::Result<String> {
    let id: i64 = ctx.param("id")?;
    Ok(format!("Todo {id}"))
});
```

Return `Json(value)` to send JSON, and `(StatusCode::CREATED, Json(value))` to
set the status too. For errors, return `Err(vito::Error::not_found())`, or
`Err(vito::Error::internal(cause))` to log the cause and send a plain `500`.

## Validation

Derive `Request` to read a struct from the request, and `Validate` to check it.
`ctx.validate()` does both:

```rust
use vito::{App, Context, Request, Validate};

#[derive(Request, Validate)]
struct GreetingRequest {
    #[request(from = Query, default = "World")]
    #[validate(min = 3, max = 50)]
    name: String,
}

router.get("/", |ctx: Context| -> vito::Result<String> {
    let data: GreetingRequest = ctx.validate()?;
    Ok(format!("Hello, {}!", data.name))
});
```

A handler that uses `?` must say it returns `vito::Result<...>` and wrap its
value in `Ok(...)`. On failure, `?` returns a `422` response listing every
problem at once:

```json
{
  "message": "The request is invalid.",
  "errors": { "name": ["must be at least 3 characters"] }
}
```

`#[request(...)]` options:

| Option    | Description                                                                           |
| --------- | ------------------------------------------------------------------------------------- |
| `from`    | Where the value comes from: `Query`, `Header` or `Body`. Required.                    |
| `name`    | The name in the request. Defaults to the field name (headers: `api_key` → `api-key`). |
| `default` | Used when the value is missing, e.g. `default = "World"` or `default = 1`.            |

A field is required unless it is an `Option` or has a `default`. Its type can
be anything that implements `FromStr`, such as `String`, `u32` or `bool`.

`Body` reads a field of a JSON object, and its type can be anything that
implements serde's `Deserialize`. The request must have the header
`Content-Type: application/json`. Invalid JSON returns a `400`, and a JSON body
over 2 MB a `413`.

`#[validate(...)]` rules:

| Rule  | Strings               | `Vec`s           | Numbers    |
| ----- | --------------------- | ---------------- | ---------- |
| `min` | at least n characters | at least n items | at least n |
| `max` | at most n characters  | at most n items  | at most n  |

Bounds are inclusive, and an `Option` that is `None` passes.

## Database

Turn on the `db` feature to use PostgreSQL through
[vito-db](https://github.com/zerotrait/vito/tree/main/vito-db):

```toml
vito = { version = "0.1", features = ["db"] }
```

```rust
async fn show(ctx: Context) -> vito::Result<String> {
    let id: i64 = ctx.param("id")?;
    let (title,): (String,) = ctx
        .db()
        .query("SELECT title FROM todos WHERE id = $1")
        .bind(id)
        .one()
        .await?;
    Ok(title)
}

App::new()
    .configure()
    .with_database()
    .with_migrations("migrations") // Optional: run new migrations on startup
    .with_router(|router| {
        router.get("/todos/{id}", show);
    });
```

With `?`, a missing row becomes a `404`, a duplicate value a `409`, and any other
database error a `500`. The cause of a `500` is logged, not sent to the client.

See the [vito-db README](https://github.com/zerotrait/vito/tree/main/vito-db) for
queries, transactions and migrations.

## API docs

Turn on the `openapi` feature to generate an OpenAPI document and a docs page
through [vito-openapi](https://github.com/zerotrait/vito/tree/main/vito-openapi):

```toml
vito = { version = "0.1", features = ["openapi"] }
```

Add `#[openapi]` to the handlers you want to document:

```rust
/// Shows a todo.
#[openapi]
async fn show(ctx: Context) -> vito::Result<Json<Todo>> {
    let id: i64 = ctx.param("id")?;
    // ...
}

App::new()
    .with_openapi(OpenApi::new("Todo API", "1.0.0"))
    .with_router(|router| {
        router.get("/todos/{id}", show);
    });
```

The docs are at `/docs`, shown with [Scalar](https://scalar.com), and the OpenAPI
document is at `/openapi.json`. The path, parameters, request body, responses and
validation rules come from your code.

See the [vito-openapi README](https://github.com/zerotrait/vito/tree/main/vito-openapi)
for how to describe your types and all options.

## Frontend

Turn on the `ui` feature to show pages written in Svelte, through
[vito-ui](https://github.com/zerotrait/vito/tree/main/vito-ui):

```toml
vito = { version = "0.1", features = ["ui"] }
```

```rust
async fn index(ctx: Context) -> Response {
    let todos = load_todos().await;
    ctx.page("Todos/Index", IndexPage { todos }) // frontend/src/pages/Todos/Index.svelte
}

App::new()
    .configure()
    .with_ui(Ui::new().title("Todos"))
    .with_router(|router| {
        router.get("/", index);
    });
```

vito-ui speaks the [Inertia](https://inertiajs.com) protocol, so the browser side is
`@inertiajs/svelte`. Validation errors from a form go back to the page that sent
it. In development, set `VITE_DEV_SERVER` to use the Vite dev server; in
production, the build goes in a `dist` folder next to the binary.

See the [vito-ui README](https://github.com/zerotrait/vito/tree/main/vito-ui) for
setting up the Svelte project, forms and deployment.

## Configuration

`configure()` loads a `.env` file from the working directory, if there is one,
then reads these environment variables. Anything not set keeps its default.

| Variable                   | Default                       | Description                                        |
| -------------------------- | ----------------------------- | -------------------------------------------------- |
| `HTTP_ADDRESS`             | `0.0.0.0:3000`                | Address the server listens on                      |
| `RUST_LOG`                 | `info`                        | Log level, e.g. `debug`, `warn`, `vito=debug`      |
| `DATABASE_URL`             | Required by `with_database()` | e.g. `postgres://user:password@localhost:5432/app` |
| `DATABASE_MAX_CONNECTIONS` | `10`                          | Most database connections open at once             |
| `VITE_DEV_SERVER`          | Not set                       | e.g. `http://localhost:5173`, see [Frontend](#frontend) |

A missing `.env` file is fine. A `.env` file that cannot be parsed makes `run()`
return an error.

## Logging

`run()` logs to the terminal at level `info`, starting with the address it is
listening on:

```
INFO vito::app: Running HTTP server on http://0.0.0.0:3000
```

Change the level with `RUST_LOG`. If your application sets up its own
[`tracing`](https://github.com/tokio-rs/tracing) subscriber first, vito uses
yours instead.

## Examples

Run the examples from the repository root:

```sh
cargo run -p hello-world
cargo run -p validation   # then try http://localhost:3000/?name=Al
```

The [todo](https://github.com/zerotrait/vito/tree/main/examples/todo) example is a
JSON API that needs PostgreSQL:

```sh
docker run --rm -d --name vito-todo -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:18-alpine
DATABASE_URL=postgres://postgres:postgres@localhost/postgres cargo run -p todo
```

```sh
curl localhost:3000/todos --json '{"title": "Buy milk"}'
curl localhost:3000/todos
curl localhost:3000/todos/1 -X PATCH --json '{"completed": true}'
curl localhost:3000/todos/1 -X DELETE
```

Its API docs are at <http://localhost:3000/docs>.

The [todo-svelte](https://github.com/zerotrait/vito/tree/main/examples/todo-svelte)
example has a Svelte frontend and needs Node.js:

```sh
cd examples/todo-svelte/frontend && npm install && npm run build && cd -
cargo run -p todo-svelte   # then open http://localhost:3000
```

For development, run `npm run dev` in `examples/todo-svelte/frontend` instead of
`npm run build`, and start the server with
`VITE_DEV_SERVER=http://localhost:5173 cargo run -p todo-svelte`.

## License

[MIT](LICENSE)
