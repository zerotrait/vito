use std::io;
#[cfg(feature = "db")]
use std::path::PathBuf;

use crate::Router;

const DEFAULT_HTTP_ADDRESS: &str = "0.0.0.0:3000";

/// The application entry point: configure it, add routes, then `run` it.
pub struct App {
    http_address: String,
    router: Router,
    config_error: Option<io::Error>,
    #[cfg(feature = "db")]
    database: Option<DatabaseSetup>,
    #[cfg(feature = "openapi")]
    openapi: Option<crate::OpenApi>,
    #[cfg(feature = "ui")]
    ui: Option<crate::Ui>,
}

/// What to do with the database when the application starts.
#[cfg(feature = "db")]
#[derive(Default)]
struct DatabaseSetup {
    migrations: Option<PathBuf>,
}

impl App {
    pub fn new() -> Self {
        Self {
            http_address: DEFAULT_HTTP_ADDRESS.to_owned(),
            router: Router::default(),
            config_error: None,
            #[cfg(feature = "db")]
            database: None,
            #[cfg(feature = "openapi")]
            openapi: None,
            #[cfg(feature = "ui")]
            ui: None,
        }
    }

    /// Loads a `.env` file if there is one, then reads settings from the environment.
    ///
    /// Settings that are not set keep their defaults:
    /// - `HTTP_ADDRESS`: `0.0.0.0:3000`
    ///
    /// A malformed `.env` file is reported when [`App::run`] is called.
    pub fn configure(mut self) -> Self {
        if let Err(err) = dotenvy::dotenv()
            && !err.not_found()
        {
            self.config_error = Some(io::Error::other(format!("failed to load .env: {err}")));
        }

        if let Ok(address) = std::env::var("HTTP_ADDRESS") {
            self.http_address = address;
        }

        self
    }

    /// Adds routes. Can be called more than once; routes accumulate.
    pub fn with_router(mut self, f: impl FnOnce(&mut Router)) -> Self {
        f(&mut self.router);
        self
    }

    /// Connects to PostgreSQL when the application starts, so handlers can use
    /// [`Context::db`](crate::Context::db).
    ///
    /// Reads these environment variables, which [`App::configure`] can load from `.env`:
    /// - `DATABASE_URL`: required
    /// - `DATABASE_MAX_CONNECTIONS`: `10`
    ///
    /// If the connection fails, [`App::run`] returns an error.
    #[cfg(feature = "db")]
    pub fn with_database(mut self) -> Self {
        self.database.get_or_insert_default();
        self
    }

    /// Runs the new migrations in a directory when the application starts, before it
    /// accepts requests. Also turns on [`App::with_database`].
    ///
    /// See [`Database::migrate`](crate::db::Database::migrate) for how to name the files.
    #[cfg(feature = "db")]
    pub fn with_migrations(mut self, directory: impl Into<PathBuf>) -> Self {
        self.database.get_or_insert_default().migrations = Some(directory.into());
        self
    }

    /// Serves API docs at `/docs`, and the OpenAPI document they show at `/openapi.json`.
    ///
    /// They list the routes whose handler has the [`#[openapi]`](macro@crate::openapi)
    /// attribute.
    ///
    /// ```
    /// use vito::{App, OpenApi};
    ///
    /// let app = App::new().with_openapi(OpenApi::new("Todo API", "1.0.0"));
    /// ```
    #[cfg(feature = "openapi")]
    pub fn with_openapi(mut self, openapi: crate::OpenApi) -> Self {
        self.openapi = Some(openapi);
        self
    }

    /// Serves a Svelte frontend, whose pages handlers show with
    /// [`Context::page`](crate::Context::page).
    ///
    /// When the application starts, it uses the Vite dev server if `VITE_DEV_SERVER`
    /// is set, such as `http://localhost:5173`. Otherwise it serves the output of
    /// `vite build` from [`Ui::dist_dir`](crate::Ui::dist_dir), by default a `dist`
    /// folder next to the binary, and [`App::run`] returns an error if there is none.
    ///
    /// ```
    /// use vito::{App, Ui};
    ///
    /// let app = App::new().with_ui(Ui::new().title("Todos"));
    /// ```
    #[cfg(feature = "ui")]
    pub fn with_ui(mut self, ui: crate::Ui) -> Self {
        self.ui = Some(ui);
        self
    }

    /// Binds to the configured address and serves requests until the process stops.
    ///
    /// Also starts logging to the terminal at level `info`, unless a logger is already set.
    /// Set `RUST_LOG` (for example `RUST_LOG=debug`) to change the level.
    pub async fn run(self) -> io::Result<()> {
        init_logging();

        if let Some(err) = self.config_error {
            return Err(err);
        }

        #[cfg(feature = "openapi")]
        let router = match &self.openapi {
            Some(openapi) => self.router.with_docs(openapi),
            None => self.router,
        };
        #[cfg(not(feature = "openapi"))]
        let router = self.router;

        let router = router.into_inner();
        #[cfg(feature = "ui")]
        let router = match &self.ui {
            Some(ui) => crate::ui::serve(router, crate::ui::Shell::load(ui)?),
            None => router,
        };
        #[cfg(feature = "db")]
        let router = match self.database {
            Some(setup) => {
                let database = setup.start().await.map_err(io::Error::other)?;
                router.layer(axum::Extension(database))
            }
            None => router,
        };

        let listener = tokio::net::TcpListener::bind(&self.http_address).await?;
        tracing::info!("Running HTTP server on http://{}", listener.local_addr()?);
        axum::serve(listener, router).await
    }
}

#[cfg(feature = "db")]
impl DatabaseSetup {
    async fn start(self) -> vito_db::Result<vito_db::Database> {
        let database = vito_db::Database::from_env().await?;
        tracing::info!("Connected to the database");
        if let Some(directory) = self.migrations {
            database.migrate(directory).await?;
            tracing::info!("Database migrations are up to date");
        }
        Ok(database)
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

/// Logs to the terminal at `info` by default, or at the level `RUST_LOG` sets.
/// Does nothing if the application already set up its own logger.
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
