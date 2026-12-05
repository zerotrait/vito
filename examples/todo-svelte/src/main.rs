//! A todo list with a Svelte frontend. See the README for how to run it.

use std::sync::Mutex;

use serde::Serialize;
use vito::{App, Context, Request, Response, Result, Ui, Validate, ui};

#[derive(Clone, Serialize)]
struct Todo {
    id: u64,
    title: String,
    completed: bool,
}

/// Kept in memory to keep the example short; see the `todo` example for PostgreSQL.
static TODOS: Mutex<Vec<Todo>> = Mutex::new(Vec::new());

/// The props of `frontend/src/pages/Todos/Index.svelte`.
#[derive(Serialize)]
struct IndexPage {
    todos: Vec<Todo>,
}

#[derive(Request, Validate)]
struct NewTodo {
    #[request(from = Body)]
    #[validate(min = 3, max = 100)]
    title: String,
}

async fn index(ctx: Context) -> Response {
    let todos = TODOS.lock().unwrap().clone();
    ctx.page("Todos/Index", IndexPage { todos })
}

/// A title that is too short or too long sends the form back with the errors.
async fn create(ctx: Context) -> Result<Response> {
    let input: NewTodo = ctx.validate()?;
    let mut todos = TODOS.lock().unwrap();
    let id = todos.iter().map(|todo| todo.id).max().unwrap_or(0) + 1;
    todos.push(Todo {
        id,
        title: input.title,
        completed: false,
    });
    Ok(ui::redirect("/"))
}

async fn toggle(ctx: Context) -> Result<Response> {
    let id: u64 = ctx.param("id")?;
    let mut todos = TODOS.lock().unwrap();
    let todo = todos.iter_mut().find(|todo| todo.id == id);
    let todo = todo.ok_or_else(vito::Error::not_found)?;
    todo.completed = !todo.completed;
    Ok(ui::redirect("/"))
}

async fn delete(ctx: Context) -> Result<Response> {
    let id: u64 = ctx.param("id")?;
    TODOS.lock().unwrap().retain(|todo| todo.id != id);
    Ok(ui::redirect("/"))
}

#[tokio::main]
async fn main() {
    // A deployed app keeps the default, a `dist` folder next to the binary. The
    // example points at its source folder so that `cargo run` finds the build.
    let ui = Ui::new()
        .title("Todos")
        .dist_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/frontend/dist"));

    let app = App::new().configure().with_ui(ui).with_router(|router| {
        router
            .get("/", index)
            .post("/todos", create)
            .patch("/todos/{id}", toggle)
            .delete("/todos/{id}", delete);
    });

    app.run().await.unwrap();
}
