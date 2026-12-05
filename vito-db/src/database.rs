use std::env::{self, VarError};
use std::path::Path;

use sqlx::SqlSafeStr;
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgPool, PgPoolOptions};

use crate::{Error, Query, Result, Transaction};

const DEFAULT_MAX_CONNECTIONS: u32 = 10;

/// A pool of database connections.
///
/// Cloning is cheap, and clones share the same connections. Create one when the
/// application starts and clone it wherever it is needed.
#[derive(Clone, Debug)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    /// Connects using environment variables:
    /// - `DATABASE_URL`: required, e.g. `postgres://user:password@localhost/app`
    /// - `DATABASE_MAX_CONNECTIONS`: `10`
    ///
    /// This does not load a `.env` file itself.
    pub async fn from_env() -> Result<Self> {
        let url = read_env("DATABASE_URL")?
            .ok_or_else(|| Error::Config("DATABASE_URL is not set".to_owned()))?;
        let max_connections = parse_max_connections(read_env("DATABASE_MAX_CONNECTIONS")?)?;
        Self::open(&url, max_connections).await
    }

    /// Connects to a database URL, e.g. `postgres://user:password@localhost/app`.
    ///
    /// Fails if the database cannot be reached.
    pub async fn connect(url: &str) -> Result<Self> {
        Self::open(url, DEFAULT_MAX_CONNECTIONS).await
    }

    /// Uses an existing sqlx pool, for settings vito-db does not cover.
    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    /// The underlying sqlx pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Starts a query. Values go in `$1`, `$2`, ... and are set with [`Query::bind`].
    ///
    /// To prevent SQL injection, `sql` must be a string literal. SQL built at
    /// runtime has to be wrapped in [`AssertSqlSafe`](sqlx::AssertSqlSafe) after checking it is safe.
    pub fn query(&self, sql: impl SqlSafeStr) -> Query<&PgPool> {
        Query::new(sql, &self.pool)
    }

    /// Starts a transaction. Nothing is saved until [`Transaction::commit`].
    pub async fn begin(&self) -> Result<Transaction> {
        Ok(Transaction::new(self.pool.begin().await?))
    }

    /// Runs the migrations in a directory that have not run yet, in order.
    ///
    /// Migrations are files named `<version>_<description>.sql`, such as
    /// `0001_create_users.sql`. The directory is read when this is called, and a
    /// relative path starts from the working directory. It is safe to call from
    /// several instances of an application at once.
    pub async fn migrate(&self, directory: impl AsRef<Path>) -> Result<()> {
        let migrator = Migrator::new(directory.as_ref()).await?;
        migrator.run(&self.pool).await?;
        Ok(())
    }

    /// Closes all connections, waiting for the ones in use to finish.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    async fn open(url: &str, max_connections: u32) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(url)
            .await?;
        Ok(Self { pool })
    }
}

fn read_env(name: &str) -> Result<Option<String>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(Error::Config(format!("{name} is not valid UTF-8"))),
    }
}

fn parse_max_connections(value: Option<String>) -> Result<u32> {
    let Some(value) = value else {
        return Ok(DEFAULT_MAX_CONNECTIONS);
    };
    match value.parse() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(Error::Config(format!(
            "DATABASE_MAX_CONNECTIONS must be a whole number above 0, got `{value}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_connections_defaults_and_rejects_bad_values() {
        let parse = |value: &str| parse_max_connections(Some(value.to_owned()));

        assert_eq!(parse_max_connections(None).unwrap(), 10);
        assert_eq!(parse("25").unwrap(), 25);
        for bad in ["0", "-1", "many", ""] {
            assert!(matches!(parse(bad), Err(Error::Config(_))), "{bad:?}");
        }
    }
}
