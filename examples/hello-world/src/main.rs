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
