//! Pages rendered with Svelte and Vite for the Vito web framework.
//!
//! Speaks the [Inertia](https://inertiajs.com) protocol, so the browser side is the
//! official `@inertiajs/svelte` client.
//!
//! Use it through the `ui` feature of `vito`, not directly. See the
//! [README](https://github.com/zerotrait/vito/tree/main/vito-ui) for a guide.

mod errors;
pub mod header;
mod page;
mod shell;
mod ui;

pub use page::Page;
pub use shell::Shell;
pub use ui::Ui;

/// Used by `vito`. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    pub use crate::errors::{clear_cookie, errors_from_body, flash_cookie, read_cookie};
}
