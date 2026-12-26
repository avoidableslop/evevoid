//! evevoid: EVE Online as a native xcyOS app. This library is the whole application; `main.rs` only opens a window around it, and the tests
//! draw it without one.

pub mod app;
pub mod cli;
pub mod desk;
pub mod fit;
pub mod grid;
pub mod home;
pub mod industry;
pub mod intel;
pub mod route;
pub mod war;
pub mod xcyos;

pub use app::{App, View, view_of};
