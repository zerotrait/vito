use sqlx::postgres::{PgArguments, PgRow};
use sqlx::{Encode, FromRow, PgExecutor, Postgres, SqlSafeStr, Type};

use crate::Result;

/// A query that is ready to run, from [`Database::query`](crate::Database::query)
/// or [`Transaction::query`](crate::Transaction::query).
///
/// Rows can be read into a tuple, such as `(i64, String)`, or into a struct that
/// derives `sqlx::FromRow`.
#[must_use = "a query does nothing until you call `one`, `optional`, `all` or `execute`"]
pub struct Query<E> {
    inner: sqlx::query::Query<'static, Postgres, PgArguments>,
    executor: E,
}

impl<E> Query<E> {
    pub(crate) fn new(sql: impl SqlSafeStr, executor: E) -> Self {
        Self {
            inner: sqlx::query(sql),
            executor,
        }
    }

    /// Sets the next placeholder: the first call sets `$1`, the second `$2`, and so on.
    pub fn bind<'t, T: Encode<'t, Postgres> + Type<Postgres>>(mut self, value: T) -> Self {
        self.inner = self.inner.bind(value);
        self
    }
}

impl<'c, E: PgExecutor<'c>> Query<E> {
    /// Returns the first row, or [`Error::NotFound`](crate::Error::NotFound) if there is none.
    pub async fn one<T: for<'r> FromRow<'r, PgRow>>(self) -> Result<T> {
        let row = self.inner.fetch_one(self.executor).await?;
        Ok(T::from_row(&row)?)
    }

    /// Returns the first row, or `None` if there is none.
    pub async fn optional<T: for<'r> FromRow<'r, PgRow>>(self) -> Result<Option<T>> {
        let row = self.inner.fetch_optional(self.executor).await?;
        Ok(row.as_ref().map(T::from_row).transpose()?)
    }

    /// Returns every row.
    pub async fn all<T: for<'r> FromRow<'r, PgRow>>(self) -> Result<Vec<T>> {
        let rows = self.inner.fetch_all(self.executor).await?;
        Ok(rows.iter().map(T::from_row).collect::<Result<_, _>>()?)
    }

    /// Runs the query and returns how many rows it affected.
    pub async fn execute(self) -> Result<u64> {
        Ok(self.inner.execute(self.executor).await?.rows_affected())
    }
}
