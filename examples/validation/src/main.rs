use vito::{App, Context, Request, Result, Validate};

#[derive(Request, Validate)]
struct GreetingRequest {
    #[request(from = Query, default = "World")]
    #[validate(min = 3, max = 50)]
    name: String,
}

#[tokio::main]
async fn main() {
    let app = App::new().configure().with_router(|router| {
        router.get("/", |ctx: Context| -> Result<String> {
            let data: GreetingRequest = ctx.validate()?; // Early return of validation errors if any

            Ok(format!("Hello, {}!", data.name))
        });
    });

    app.run().await.unwrap();
}
