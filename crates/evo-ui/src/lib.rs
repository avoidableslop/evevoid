//! The xcyOS skin for egui. `evo-theme` says which colours and which style; this crate draws them: every box is an axis-aligned rectangle on
//! whole physical pixels, so nothing is anti-aliased and the pixel style's notches are notches. Three styles (modern, terminal, pixel),
//! fifteen themes, dark and light, all selectable at run time.

pub mod backdrop;
pub mod cv;
pub mod fonts;
pub mod look_page;
pub mod skin;
pub mod vivid;
pub mod widgets;

pub use backdrop::Backdrop;
pub use cv::{BoxStyle, Cv, col};
pub use skin::{Skin, apply, clear_color};
pub use vivid::Domain;
pub use widgets::Tone;
