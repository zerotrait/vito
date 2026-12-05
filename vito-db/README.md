# vito-db

Database support for the [Vito](https://github.com/zerotrait/vito) web framework:
PostgreSQL, built on [sqlx](https://github.com/launchbadge/sqlx).

```rust,no_run
use vito_db::Database;

#[derive(sqlx::FromRow)]
struct User {
    id: i64,
    email: String,
}

#[tokio::main]
async fn main() -> vito_db::Result<()> {
    // Connects to DATABASE_URL
    let db = Database::from_env().await?;
    db.migrate("migrations").await?;

    let user: User = db
        .query("INSERT INTO users (email) VALUES ($1) RETURNING id, email")
        .bind("ann@example.com")
        .one()
        .await?;

    println!("Created user {} ({})", user.id, user.email);
    Ok(())
}
```

In a Vito application, turn on the `db` feature of `vito` instead and use
`ctx.db()`. See the [Vito README](https://github.com/zerotrait/vito#database).
`vito-db` also works on its own, as above.

## Installation

```toml
[dependencies]
vito-db = "0.1"
sqlx = { version = "0.9", default-features = false, features = ["derive"] }
tokio = { version = "1", features = ["full"] }
```

`sqlx` is only needed for `#[derive(sqlx::FromRow)]`. Leave it out if you read
rows into tuples.

## Configuration

`Database::from_env()` reads these environment variables. It does not load a
`.env` file itself; `App::configure()` in `vito` does, so call that first.

| Variable                   | Default  | Description                                       |
| -------------------------- | -------- | ------------------------------------------------- |
| `DATABASE_URL`             | Required | e.g. `postgres://user:password@localhost:5432/app` |
| `DATABASE_MAX_CONNECTIONS` | `10`     | Most connections open at once                     |

Use `Database::connect(url)` to pass the URL yourself, or
`Database::from_pool(pool)` to set up the sqlx pool yourself.

## Queries

Write SQL with `$1`, `$2`, ... and set the values in order with `bind`. Then
choose what you want back:

| Method       | Returns                                           |
| ------------ | ------------------------------------------------- |
| `one()`      | The first row, or `Error::NotFound`               |
| `optional()` | The first row, or `None`                          |
| `all()`      | Every row, as a `Vec`                             |
| `execute()`  | The number of rows affected                       |

Rows can be read into a struct that derives `sqlx::FromRow`, or into a tuple:

```rust,ignore
let (count,): (i64,) = db.query("SELECT count(*) FROM users").one().await?;
```

SQL must be a string literal, so user input can't end up in it by accident.

Turn on the `chrono`, `json` or `uuid` feature to use those column types.

## Transactions

```rust,ignore
let mut tx = db.begin().await?;
tx.query("UPDATE accounts SET balance = balance - $1 WHERE id = $2").bind(100_i64).bind(1_i64).execute().await?;
tx.query("UPDATE accounts SET balance = balance + $1 WHERE id = $2").bind(100_i64).bind(2_i64).execute().await?;
tx.commit().await?;
```

Without `commit()`, for example when `?` returns early, nothing is saved.

## Migrations

`db.migrate("migrations")` runs the `.sql` files in that directory that have not
run yet. Name them `<version>_<description>.sql`:

```text
migrations/
├── 0001_create_users.sql
└── 0002_add_user_name.sql
```

The directory is read at runtime, so deploy it along with your application.
Don't edit a migration that has already run; add a new one.

## Errors

| Error             | Meaning                                                      |
| ----------------- | ------------------------------------------------------------ |
| `NotFound`        | `one()` found no row                                         |
| `UniqueViolation` | A value that must be unique already exists, such as an email |
| `Config`          | An environment variable is missing or invalid                |
| `Migration`       | The migrations could not be read or run                      |
| `Database`        | Anything else, such as a lost connection or invalid SQL      |

## Tests

Tests that need PostgreSQL are skipped by default. To run them:

```sh
docker run --rm -d --name vito-db-test -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:18-alpine
DATABASE_URL=postgres://postgres:postgres@localhost/postgres cargo test -p vito-db -- --ignored
docker stop vito-db-test
```

## License

MIT
