//! Vito: a small web framework built on axum.

// Lets the derive macros refer to `::vito` from inside this crate too (e.g. in tests).
extern crate self as vito;

mod app;
mod context;
mod error;
mod handler;
#[cfg(all(test, feature = "openapi"))]
mod openapi_tests;
mod router;
#[cfg(feature = "ui")]
pub mod ui;
mod validation;

#[doc(hidden)]
pub mod __private;

pub use app::App;
pub use axum::Json;
pub use axum::http::StatusCode;
pub use axum::response::{IntoResponse, Response};
pub use context::Context;
pub use error::{Error, Result};
pub use handler::Handler;
pub use router::Router;
#[cfg(feature = "ui")]
pub use ui::Ui;
pub use validation::{Request, Validate, ValidationErrors};
/// Database support, from the `db` feature.
#[cfg(feature = "db")]
pub use vito_db as db;
pub use vito_macros::{Request, Validate};
#[cfg(feature = "openapi")]
pub use vito_macros::{RequestSchema, openapi};
/// API docs, from the `openapi` feature.
#[cfg(feature = "openapi")]
pub use vito_openapi as openapi;
#[cfg(feature = "openapi")]
pub use vito_openapi::{OpenApi, RequestSchema};
