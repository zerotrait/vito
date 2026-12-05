use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Page, Ui};

const DEFAULT_TEMPLATE: &str = include_str!("template.html");

/// The HTML page that loads the frontend, ready to render pages into.
///
/// Built from a [`Ui`] when the application starts.
#[derive(Debug, Clone)]
pub struct Shell {
    template: String,
    /// The `<script>` and `<link>` tags that load the frontend.
    head: String,
    version: String,
    dist_dir: Option<PathBuf>,
}

impl Shell {
    /// Uses the Vite dev server if `VITE_DEV_SERVER` is set, such as
    /// `http://localhost:5173`. Otherwise reads the Vite manifest from
    /// [`Ui::dist_dir`], which fails if there is no build there.
    pub fn load(ui: &Ui) -> io::Result<Self> {
        match std::env::var("VITE_DEV_SERVER") {
            Ok(url) if !url.trim().is_empty() => Self::dev(ui, &url),
            _ => Self::built(ui, &ui.resolved_dist_dir()?),
        }
    }

    /// Loads scripts from the Vite dev server at `url`, with hot reloading.
    pub fn dev(ui: &Ui, url: &str) -> io::Result<Self> {
        let url = url.trim().trim_end_matches('/');
        let head = format!(
            "<script type=\"module\" src=\"{url}/@vite/client\"></script>\n\
             <script type=\"module\" src=\"{url}/{entry}\"></script>",
            url = escape_html(url),
            entry = escape_html(ui.entry.trim_start_matches('/')),
        );
        Ok(Self {
            template: template(ui)?,
            head,
            version: "dev".to_owned(),
            dist_dir: None,
        })
    }

    /// Loads the files `vite build` wrote to `dir`, as listed in `.vite/manifest.json`.
    pub fn built(ui: &Ui, dir: &Path) -> io::Result<Self> {
        let path = dir.join(".vite/manifest.json");
        let bytes = std::fs::read(&path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!(
                    "failed to read the Vite manifest at {}: {err}. Run `vite build` with \
                     `build.manifest` on, or set VITE_DEV_SERVER to use the dev server",
                    path.display()
                ),
            )
        })?;
        let manifest: Value = serde_json::from_slice(&bytes).map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("failed to parse {}: {err}", path.display()),
            )
        })?;
        Ok(Self {
            template: template(ui)?,
            head: built_tags(&manifest, &ui.entry)?,
            version: format!("{:016x}", fnv1a(&bytes)),
            dist_dir: Some(dir.to_owned()),
        })
    }

    /// Changes whenever the built files do, so open pages know to reload.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The directory of built files to serve, or `None` when using the dev server.
    pub fn dist_dir(&self) -> Option<&Path> {
        self.dist_dir.as_deref()
    }

    /// The whole HTML document for a first visit to `page`.
    pub fn render(&self, page: &Page) -> String {
        // In a <script>, `</` would end the element early; JSON allows escaping both.
        let json = page.to_json().replace('/', "\\/").replace('<', "\\u003c");
        let body = format!(
            "<script data-page=\"app\" type=\"application/json\">{json}</script>\n\
             <div id=\"app\"></div>"
        );
        self.template
            .replacen("%vito.head%", &self.head, 1)
            .replacen("%vito.body%", &body, 1)
    }
}

/// The template with the title filled in, checked for the placeholders.
fn template(ui: &Ui) -> io::Result<String> {
    let template = ui.template.as_deref().unwrap_or(DEFAULT_TEMPLATE);
    for placeholder in ["%vito.head%", "%vito.body%"] {
        if !template.contains(placeholder) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("the UI template has no `{placeholder}`"),
            ));
        }
    }
    Ok(template.replace("%vito.title%", &escape_html(&ui.title)))
}

/// Styles, preloads for imported chunks, then the entry script.
fn built_tags(manifest: &Value, entry: &str) -> io::Result<String> {
    let entry = entry.trim_start_matches('/');
    let Some(chunk) = manifest.get(entry) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("the Vite manifest has no entry `{entry}`; set it with `Ui::entry`"),
        ));
    };

    let mut styles = Vec::new();
    let mut preloads = Vec::new();
    let mut seen = HashSet::new();
    collect(manifest, chunk, &mut styles, &mut preloads, &mut seen);

    let mut tags = Vec::new();
    for file in styles {
        tags.push(format!(
            "<link rel=\"stylesheet\" href=\"/{}\" />",
            escape_html(file)
        ));
    }
    for file in preloads {
        tags.push(format!(
            "<link rel=\"modulepreload\" href=\"/{}\" />",
            escape_html(file)
        ));
    }
    if let Some(file) = chunk["file"].as_str() {
        tags.push(format!(
            "<script type=\"module\" src=\"/{}\"></script>",
            escape_html(file)
        ));
    }
    Ok(tags.join("\n"))
}

/// Gathers the styles of a chunk and of everything it imports, and the files of
/// the imported chunks.
fn collect<'a>(
    manifest: &'a Value,
    chunk: &'a Value,
    styles: &mut Vec<&'a str>,
    preloads: &mut Vec<&'a str>,
    seen: &mut HashSet<&'a str>,
) {
    for file in strings(&chunk["css"]) {
        if seen.insert(file) {
            styles.push(file);
        }
    }
    for key in strings(&chunk["imports"]) {
        let Some(import) = manifest.get(key) else {
            continue;
        };
        if let Some(file) = import["file"].as_str()
            && seen.insert(file)
        {
            preloads.push(file);
            collect(manifest, import, styles, preloads, seen);
        }
    }
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// A hash that stays the same across builds of the program, unlike `DefaultHasher`.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn manifest() -> Value {
        json!({
            "src/main.js": {
                "file": "assets/main-a1.js",
                "isEntry": true,
                "css": ["assets/main-b2.css"],
                "imports": ["_shared-c3.js"]
            },
            "_shared-c3.js": {
                "file": "assets/shared-c3.js",
                "css": ["assets/shared-d4.css"]
            }
        })
    }

    #[test]
    fn lists_styles_preloads_and_the_entry() {
        assert_eq!(
            built_tags(&manifest(), "src/main.js").unwrap(),
            "<link rel=\"stylesheet\" href=\"/assets/main-b2.css\" />\n\
             <link rel=\"stylesheet\" href=\"/assets/shared-d4.css\" />\n\
             <link rel=\"modulepreload\" href=\"/assets/shared-c3.js\" />\n\
             <script type=\"module\" src=\"/assets/main-a1.js\"></script>"
        );
    }

    #[test]
    fn reports_a_missing_entry() {
        let err = built_tags(&manifest(), "src/main.ts").unwrap_err();
        assert!(err.to_string().contains("`src/main.ts`"), "{err}");
    }

    #[test]
    fn renders_the_page_safely_into_the_template() {
        let shell = Shell::dev(&Ui::new().title("A & B"), "http://localhost:5173/").unwrap();
        let page = Page::new(
            "Home",
            json!({ "bio": "</script><script>alert(1)</script>" }),
            "/",
            "dev",
        );
        let html = shell.render(&page);

        assert!(html.contains("<title>A &amp; B</title>"));
        assert!(html.contains("src=\"http://localhost:5173/@vite/client\""));
        assert!(html.contains("src=\"http://localhost:5173/src/main.js\""));
        assert!(html.contains(r#"<script data-page="app" type="application/json">{"#));
        assert!(!html.contains("</script><script>alert"));
        assert!(html.contains("\\u003c\\/script>"));
        assert!(html.contains("<div id=\"app\"></div>"));
    }

    #[test]
    fn checks_a_custom_template() {
        let err = Shell::dev(&Ui::new().template("<body>%vito.body%</body>"), "x").unwrap_err();
        assert!(err.to_string().contains("%vito.head%"), "{err}");
    }

    #[test]
    fn reads_a_build_and_versions_it() {
        let dir = std::env::temp_dir().join(format!("vito-ui-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".vite")).unwrap();
        std::fs::write(dir.join(".vite/manifest.json"), manifest().to_string()).unwrap();

        let shell = Shell::built(&Ui::new(), &dir).unwrap();
        assert_eq!(shell.version().len(), 16);
        assert_eq!(shell.dist_dir(), Some(dir.as_path()));
        std::fs::remove_dir_all(&dir).unwrap();

        let err = Shell::built(&Ui::new(), &dir).unwrap_err();
        assert!(err.to_string().contains("VITE_DEV_SERVER"), "{err}");
    }
}
