//! How evevoid plugs into xcyOS. Each module is one hook of oxcyde (xcywm, xcysh, the apps), written to the contract that oxcyde's own code
//! enforces, and checked against that code where it can be compiled (`tools/oracle-hooks`):
//!
//! | module | hook |
//! |---|---|
//! | [`manifest`] | the launcher's actions, a manifest in `integrations/` that `xcysh` loads |
//! | [`bar`] | a bar module and desktop widget from a script (EVE time, the countdown to downtime) |
//! | [`link`] | `evevoid://` and `https://eve.xcy.cx/…` links, resolved by the same grammar as the command line |
//! | [`instance`] | one running evevoid: a second start hands its request to the first and leaves |
//! | [`xcywm`] | the compositor's own IPC: raise the window, ask which window is ours |
//! | [`files`] | the desktop entry, autostart entry, window rule and where each goes |
//! | [`bus`] | the session bus: notifications, the tray, the dock badge (`org.freedesktop.Notifications`, StatusNotifierItem, Unity LauncherEntry) |
//!
//! Everything except [`bus`] is plain std and pure where it can be, so it is tested without a desktop.

pub mod bar;
pub mod bus;
pub mod files;
pub mod instance;
pub mod link;
pub mod manifest;
pub mod xcywm;

/// the Wayland `app_id`, the desktop entry's name, the tray item's id: one name everywhere, so a window rule, a dock pin and a launcher entry all mean this app
pub const APP_ID: &str = "cx.xcy.evevoid";
pub const DESKTOP_FILE: &str = "cx.xcy.evevoid.desktop";
/// the URL scheme the desktop entry claims
pub const SCHEME: &str = "evevoid";
pub const SITE_HOST: &str = "eve.xcy.cx";
pub const SITE: &str = "https://eve.xcy.cx";
pub const NATIVE_PAGE: &str = "https://eve.xcy.cx/native";
pub const REPO: &str = "https://github.com/avoidableslop/evevoid";
