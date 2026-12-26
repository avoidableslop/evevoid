//! Where evevoid meets oxcyde. Under oxcyde the shell writes `~/.config/xcywm/style.json` from its settings (settings → look), and every
//! module reads it, with `style.<module>.json` holding only what one module does differently. evevoid reads exactly that, and never writes
//! there: a choice made inside evevoid goes to `~/.config/evevoid/look.json`, which says whether to follow oxcyde or to keep its own.

pub mod paths;
pub mod store;
pub mod watch;

pub use store::{Source, Store};
pub use watch::Watcher;

/// the module name oxcyde knows this program by: `style.evevoid.json`
pub const MODULE: &str = "evevoid";
