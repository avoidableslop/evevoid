//! evevoid: EVE Online as a native xcyOS app. This library is the whole application; `main.rs` only opens a window around it, and the tests
//! draw it without one.

pub mod app;
pub mod home;

pub use app::{App, View};
