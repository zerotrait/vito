use vito::openapi::utoipa;
use vito::{
    App, Context, Json, OpenApi, Request, RequestSchema, Result, StatusCode, Validate, openapi,
};

#[derive(serde::Serialize, sqlx::FromRow, utoipa::ToSchema)]
struct Todo {
    id: i64,
    title: String,
    completed: bool,
}

#[derive(Request, RequestSchema, Validate)]
struct CreateTodo {
    #[request(from = Body)]
    #[validate(min = 1, max = 200)]
    title: String,
}

#[derive(Request, RequestSchema, Validate)]
struct UpdateTodo {
    #[request(from = Body)]
    #[validate(min = 1, max = 200)]
    title: Option<String>,
    #[request(from = Body)]
    completed: Option<bool>,
}

#[tokio::main]
async fn main() {
    let app = App::new()
        .configure()
        .with_migrations(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
        // Docs on /docs, OpenAPI document on /openapi.json
        .with_openapi(OpenApi::new("Todo API", "1.0.0"))
        .with_router(|router| {
            router
                .get("/todos", list)
                .post("/todos", create)
                .get("/todos/{id}", show)
                .patch("/todos/{id}", update)
                .delete("/todos/{id}", delete);
        });

    app.run().await.unwrap();
}

/// Lists all todos.
#[openapi]
async fn list(ctx: Context) -> Result<Json<Vec<Todo>>> {
    let todos = ctx
        .db()
        .query("SELECT * FROM todos ORDER BY id")
        .all()
        .await?;

    Ok(Json(todos))
}

/// Creates a todo.
#[openapi(status = 201)]
async fn create(ctx: Context) -> Result<(StatusCode, Json<Todo>)> {
    let data: CreateTodo = ctx.validate()?;
    let todo = ctx
        .db()
        .query("INSERT INTO todos (title) VALUES ($1) RETURNING *")
        .bind(data.title)
        .one()
        .await?;

    Ok((StatusCode::CREATED, Json(todo)))
}

/// Shows a todo.
#[openapi]
async fn show(ctx: Context) -> Result<Json<Todo>> {
    let id: i64 = ctx.param("id")?;
    let todo = ctx
        .db()
        .query("SELECT * FROM todos WHERE id = $1")
        .bind(id)
        .one() // Returns a 404 response if there is no such todo
        .await?;

    Ok(Json(todo))
}

/// Updates a todo.
///
/// Fields that are left out keep their value.
#[openapi]
async fn update(ctx: Context) -> Result<Json<Todo>> {
    let id: i64 = ctx.param("id")?;
    let data: UpdateTodo = ctx.validate()?;
    let todo = ctx
        .db()
        .query(
            "UPDATE todos
             SET title = COALESCE($2, title), completed = COALESCE($3, completed)
             WHERE id = $1
             RETURNING *",
        )
        .bind(id)
        .bind(data.title)
        .bind(data.completed)
        .one()
        .await?;

    Ok(Json(todo))
}

/// Deletes a todo.
#[openapi(status = 204)]
async fn delete(ctx: Context) -> Result<StatusCode> {
    let id: i64 = ctx.param("id")?;
    let deleted = ctx
        .db()
        .query("DELETE FROM todos WHERE id = $1")
        .bind(id)
        .execute()
        .await?;

    if deleted == 0 {
        return Err(vito::Error::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}
