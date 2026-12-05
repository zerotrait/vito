//! These tests need a PostgreSQL server whose user may create databases:
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost/postgres \
//!     cargo test -p vito-db -- --ignored
//! ```
//!
//! Each `sqlx::test` gets its own empty database.

use vito_db::{Database, Error, Result};
use sqlx::PgPool;

const MIGRATIONS: &str = "tests/migrations";
const INSERT: &str = "INSERT INTO users (email, name) VALUES ($1, $2)";

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct User {
    email: String,
    name: Option<String>,
}

async fn migrated(pool: PgPool) -> Result<Database> {
    let db = Database::from_pool(pool);
    db.migrate(MIGRATIONS).await?;
    Ok(db)
}

async fn count(db: &Database) -> Result<i64> {
    let (count,) = db.query("SELECT count(*) FROM users").one().await?;
    Ok(count)
}

#[tokio::test]
#[ignore = "needs PostgreSQL"]
async fn connects_from_env() -> Result<()> {
    let db = Database::from_env().await?;
    let (one,): (i32,) = db.query("SELECT 1").one().await?;
    assert_eq!(one, 1);

    db.close().await;
    assert!(db.query("SELECT 1").execute().await.is_err());
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "needs PostgreSQL"]
async fn reads_and_writes_rows(pool: PgPool) -> Result<()> {
    let db = migrated(pool).await?;

    // Borrowed, owned and missing values can all be bound.
    let email = String::from("a@example.com");
    assert_eq!(
        db.query(INSERT).bind(&email).bind("Ann").execute().await?,
        1
    );
    db.query(INSERT)
        .bind("b@example.com")
        .bind(None::<String>)
        .execute()
        .await?;

    let users: Vec<User> = db.query("SELECT * FROM users ORDER BY id").all().await?;
    let ann = User {
        email,
        name: Some("Ann".to_owned()),
    };
    let b = User {
        email: "b@example.com".to_owned(),
        name: None,
    };
    assert_eq!(users, [ann, b]);

    let by_email = "SELECT * FROM users WHERE email = $1";
    let found: Option<User> = db.query(by_email).bind("a@example.com").optional().await?;
    assert_eq!(found.as_ref(), users.first());
    let missing: Option<User> = db.query(by_email).bind("x@example.com").optional().await?;
    assert_eq!(missing, None);
    let missing = db.query(by_email).bind("x@example.com").one::<User>().await;
    assert!(matches!(missing, Err(Error::NotFound)));
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "needs PostgreSQL"]
async fn reports_errors_by_kind(pool: PgPool) -> Result<()> {
    let db = migrated(pool).await?;

    db.query(INSERT)
        .bind("a@example.com")
        .bind("Ann")
        .execute()
        .await?;
    let duplicate = db
        .query(INSERT)
        .bind("a@example.com")
        .bind("Al")
        .execute()
        .await;
    let Err(Error::UniqueViolation { constraint, .. }) = duplicate else {
        panic!("expected a unique violation, got {duplicate:?}");
    };
    assert_eq!(constraint.as_deref(), Some("users_email_key"));

    let invalid = db.query("SELECT * FROM missing_table").execute().await;
    assert!(matches!(invalid, Err(Error::Database(_))));
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "needs PostgreSQL"]
async fn saves_transactions_only_on_commit(pool: PgPool) -> Result<()> {
    let db = migrated(pool).await?;

    let mut tx = db.begin().await?;
    tx.query(INSERT)
        .bind("dropped@example.com")
        .bind("A")
        .execute()
        .await?;
    drop(tx);
    assert_eq!(count(&db).await?, 0);

    let mut tx = db.begin().await?;
    tx.query(INSERT)
        .bind("undone@example.com")
        .bind("A")
        .execute()
        .await?;
    tx.rollback().await?;
    assert_eq!(count(&db).await?, 0);

    let mut tx = db.begin().await?;
    tx.query(INSERT)
        .bind("a@example.com")
        .bind("A")
        .execute()
        .await?;
    tx.query(INSERT)
        .bind("b@example.com")
        .bind("B")
        .execute()
        .await?;
    assert_eq!(count(&db).await?, 0, "not visible before commit");
    tx.commit().await?;
    assert_eq!(count(&db).await?, 2);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "needs PostgreSQL"]
async fn runs_each_migration_once(pool: PgPool) -> Result<()> {
    let db = migrated(pool).await?;
    db.migrate(MIGRATIONS).await?;
    assert_eq!(count(&db).await?, 0);

    let missing = db.migrate("tests/no-such-directory").await;
    assert!(matches!(missing, Err(Error::Migration(_))));
    Ok(())
}

/// Handlers run on a multi-threaded runtime, so these futures must be `Send`.
#[test]
fn futures_are_send() {
    fn assert_send<T: Send>(_: T) {}

    #[allow(dead_code)]
    fn check(db: Database) {
        assert_send(async move {
            let mut tx = db.begin().await?;
            tx.query(INSERT).bind("a").bind("b").execute().await?;
            let user: User = tx.query("SELECT * FROM users").one().await?;
            tx.commit().await?;
            db.query("SELECT * FROM users").all::<User>().await?;
            Ok::<_, Error>(user)
        });
    }
}
