//! The look of xcyOS as data. No drawing and no I/O: fifteen themes, three styles, dark and light, and the maths that turns five colours
//! (or one accent) into every shade a program draws with. It is the maths of oxcyde's `xcywm-px`, so a theme here is the same colour as in
//! xcysh; `tests/oracle.rs` proves it against the original.

pub mod backdrop;
pub mod color;
pub mod look;
pub mod style;
pub mod theme;

pub use color::C;
pub use look::{Look, Settings};
pub use style::{Corners, Kind, Shadow, Style};
pub use theme::{PRESETS, Palette, Preset, Theme};
