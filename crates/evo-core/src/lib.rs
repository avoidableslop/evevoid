//! The part of evevoid that is about EVE Online and not about a screen: no drawing, no I/O. It holds the module registry and the
//! command grammar (`MKT TRITANIUM`, `MAP JITA`), eve's number formats and the module cards' wave, each checked against the web app's own
//! code by a parity fixture.

pub mod format;
pub mod modules;
mod table;
pub mod wave;

pub use modules::{AppAction, AppPage, GROUPS, Group, MODULES, Module, Switch, app_action, app_page, domain_of, module_at, resolve_command, search_modules};
