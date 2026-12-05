use std::fmt;

use sqlx::migrate::MigrateError;

/// `Result` with vito-db's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What can go wrong when using the database.
///
/// Messages can contain details such as table names, so log them rather than
/// sending them to clients.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// [`Query::one`](crate::Query::one) found no row.
    NotFound,
    /// The query would have duplicated a value that must be unique, such as an email.
    UniqueViolation {
        /// The name of the constraint, e.g. `users_email_key`.
        constraint: Option<String>,
        source: sqlx::Error,
    },
    /// A setting is missing or invalid.
    Config(String),
    /// The migrations could not be read or run.
    Migration(MigrateError),
    /// Any other error, such as a lost connection or invalid SQL.
    Database(sqlx::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("no row found"),
            Self::UniqueViolation { source, .. } => write!(f, "{source}"),
            Self::Config(message) => f.write_str(message),
            Self::Migration(err) => write!(f, "migration failed: {err}"),
            Self::Database(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotFound | Self::Config(_) => None,
            Self::UniqueViolation { source, .. } => Some(source),
            Self::Migration(err) => Some(err),
            Self::Database(err) => Some(err),
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::NotFound,
            sqlx::Error::Database(db) if db.is_unique_violation() => Self::UniqueViolation {
                constraint: db.constraint().map(str::to_owned),
                source: err,
            },
            _ => Self::Database(err),
        }
    }
}

impl From<MigrateError> for Error {
    fn from(err: MigrateError) -> Self {
        Self::Migration(err)
    }
}
