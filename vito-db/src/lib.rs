//! Database support for the Vito web framework: PostgreSQL, built on sqlx.
//!
//! ```no_run
//! # async fn example() -> vito_db::Result<()> {
//! use vito_db::Database;
//!
//! // Connects to `DATABASE_URL`
//! let db = Database::from_env().await?;
//! db.migrate("migrations").await?;
//!
//! let (name,): (String,) = db
//!     .query("SELECT name FROM users WHERE id = $1")
//!     .bind(1_i64)
//!     .one()
//!     .await?;
//! # Ok(())
//! # }
//! ```

mod database;
mod error;
mod query;
mod transaction;

pub use database::Database;
pub use error::{Error, Result};
pub use query::Query;
pub use transaction::Transaction;

/// The sqlx version vito-db uses, for anything vito-db does not cover.
pub use sqlx;
