use std::path::{Path, PathBuf};

/// Settings for the frontend. Pass it to `App::with_ui`.
///
/// ```
/// use vito_ui::Ui;
///
/// let ui = Ui::new().title("Todos").entry("src/main.ts");
/// ```
#[derive(Debug, Clone)]
pub struct Ui {
    pub(crate) entry: String,
    pub(crate) dist_dir: PathBuf,
    pub(crate) title: String,
    pub(crate) template: Option<String>,
}

impl Ui {
    pub fn new() -> Self {
        Self {
            entry: "src/main.js".to_owned(),
            dist_dir: PathBuf::from("dist"),
            title: String::new(),
            template: None,
        }
    }

    /// The script that starts the frontend, relative to the Vite project root, as
    /// in `build.rollupOptions.input`. Defaults to `src/main.js`.
    pub fn entry(mut self, entry: impl Into<String>) -> Self {
        self.entry = entry.into();
        self
    }

    /// Where `vite build` put its output. Defaults to `dist`.
    ///
    /// A relative path is relative to the directory of the running program, so a
    /// `dist` folder next to the binary is found wherever the program is started from.
    pub fn dist_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.dist_dir = dir.into();
        self
    }

    /// The `<title>` of the default HTML template.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Replaces the default HTML template. It must contain `%vito.head%`, where the
    /// script and style tags go, and `%vito.body%`, where the page goes.
    /// `%vito.title%` is replaced with the [title](Ui::title).
    ///
    /// ```
    /// # use vito_ui::Ui;
    /// let ui = Ui::new().template(
    ///     r#"<!doctype html>
    /// <html lang="en">
    ///   <head><meta charset="utf-8" /><title>%vito.title%</title>%vito.head%</head>
    ///   <body class="antialiased">%vito.body%</body>
    /// </html>"#,
    /// );
    /// ```
    pub fn template(mut self, html: impl Into<String>) -> Self {
        self.template = Some(html.into());
        self
    }

    /// [`Ui::dist_dir`], made absolute.
    pub(crate) fn resolved_dist_dir(&self) -> std::io::Result<PathBuf> {
        if self.dist_dir.is_absolute() {
            return Ok(self.dist_dir.clone());
        }
        let exe = std::env::current_exe()?;
        let dir = exe.parent().unwrap_or(Path::new("."));
        Ok(dir.join(&self.dist_dir))
    }
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}
