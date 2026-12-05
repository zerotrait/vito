use sqlx::{PgConnection, Postgres, SqlSafeStr};

use crate::{Query, Result};

/// A group of queries that are saved together or not at all.
///
/// Dropping a transaction without calling [`commit`](Self::commit) undoes it, so
/// returning early with `?` is safe.
#[must_use = "a transaction is undone unless you call `commit`"]
pub struct Transaction {
    inner: sqlx::Transaction<'static, Postgres>,
}

impl Transaction {
    pub(crate) fn new(inner: sqlx::Transaction<'static, Postgres>) -> Self {
        Self { inner }
    }

    /// Starts a query inside this transaction. Works like
    /// [`Database::query`](crate::Database::query).
    pub fn query(&mut self, sql: impl SqlSafeStr) -> Query<&mut PgConnection> {
        Query::new(sql, &mut *self.inner)
    }

    /// Saves everything done in this transaction.
    pub async fn commit(self) -> Result<()> {
        Ok(self.inner.commit().await?)
    }

    /// Undoes everything done in this transaction.
    pub async fn rollback(self) -> Result<()> {
        Ok(self.inner.rollback().await?)
    }
}
