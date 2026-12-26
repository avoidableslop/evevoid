//! The part of evevoid that is about EVE Online and not about a screen: no drawing, no I/O. Stage 0 holds the module registry and the
//! command grammar (`MKT TRITANIUM`, `MAP JITA`), both checked against the web app's own code. The market core, the fitting engine and the
//! rest of eve's pure logic land here in later stages, each with the same kind of parity fixture.

pub mod format;
pub mod modules;
mod table;
pub mod wave;

pub use modules::{AppAction, AppPage, GROUPS, Group, MODULES, Module, Switch, app_action, app_page, domain_of, module_at, resolve_command, search_modules};
