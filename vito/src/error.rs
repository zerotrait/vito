use std::fmt;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::ValidationErrors;

/// `Result` with vito's [`Error`], for handlers that use `?`.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error a handler can return. It becomes a JSON error response.
#[derive(Debug)]
pub struct Error {
    status: StatusCode,
    message: String,
    errors: Option<ValidationErrors>,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl Error {
    /// `422 Unprocessable Entity` listing what is wrong with each field.
    pub fn validation(errors: ValidationErrors) -> Self {
        Self {
            errors: Some(errors),
            ..Self::new(StatusCode::UNPROCESSABLE_ENTITY, "The request is invalid.")
        }
    }

    /// `404 Not Found`.
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "Not found.")
    }

    /// `500 Internal Server Error`, for failures that are not the client's fault.
    ///
    /// The cause is logged, and the client only sees a general message.
    pub fn internal(cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self {
            source: Some(cause.into()),
            ..Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong.")
        }
    }

    pub(crate) fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            errors: None,
            source: None,
        }
    }

    /// The HTTP status code of the response, e.g. `422`.
    pub fn status(&self) -> u16 {
        self.status.as_u16()
    }

    /// Field errors, if this is a validation error.
    pub fn validation_errors(&self) -> Option<&ValidationErrors> {
        self.errors.as_ref()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_deref().map(|err| err as _)
    }
}

impl From<ValidationErrors> for Error {
    fn from(errors: ValidationErrors) -> Self {
        Self::validation(errors)
    }
}

/// A missing row becomes `404`, a duplicate value `409`, and anything else `500`.
#[cfg(feature = "db")]
impl From<vito_db::Error> for Error {
    fn from(err: vito_db::Error) -> Self {
        match err {
            vito_db::Error::NotFound => Self::not_found(),
            vito_db::Error::UniqueViolation { .. } => Self {
                source: Some(err.into()),
                ..Self::new(StatusCode::CONFLICT, "This already exists.")
            },
            _ => Self::internal(err),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        if self.status.is_server_error()
            && let Some(source) = &self.source
        {
            tracing::error!("Request failed: {source}");
        }

        let mut body = serde_json::json!({ "message": self.message });
        if let Some(errors) = self.errors {
            body["errors"] = serde_json::to_value(errors).unwrap_or_default();
        }
        (self.status, axum::Json(body)).into_response()
    }
}

#[cfg(all(test, feature = "db"))]
mod tests {
    use super::*;

    #[test]
    fn database_errors_become_responses_without_details() {
        let error = |err: vito_db::Error| {
            let err = Error::from(err);
            (err.status(), err.to_string())
        };
        let duplicate = vito_db::Error::UniqueViolation {
            constraint: Some("users_email_key".to_owned()),
            source: vito_db::sqlx::Error::PoolClosed,
        };

        assert_eq!(
            error(vito_db::Error::NotFound),
            (404, "Not found.".to_owned())
        );
        assert_eq!(error(duplicate), (409, "This already exists.".to_owned()));
        assert_eq!(
            error(vito_db::Error::Config("secret".to_owned())),
            (500, "Something went wrong.".to_owned())
        );
    }
}
