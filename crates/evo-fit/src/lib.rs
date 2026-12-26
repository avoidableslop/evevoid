//! eve.xcy.cx's fitting engine in Rust: the dogma evaluator, the ship's figures, the reactive armor hardener, the capacitor simulation
//! and the EFT reader. Pure: no window, no file, no network. Every figure is checked against eve's own engine, run on hundreds of fits
//! by `tools/gen-fit.mjs`.

// eve's guards are written `!(x > 0)`, which holds for NaN as well as for zero and below; the port keeps the form so that it reads as eve's
// does and treats NaN the way eve does.
#![allow(clippy::neg_cmp_op_on_partial_ord, reason = "JavaScript's `!(x > 0)` is true for NaN; the port keeps the guard as eve wrote it")]

pub mod capsim;
pub mod damage;
pub mod data;
pub mod dogma;
pub mod fit;
pub mod rah;
pub mod stats;

pub use data::{FitDb, Slot};
pub use dogma::{Calc, DroneIn, FitInput, ModuleIn};
pub use fit::{Analysis, Metrics, ParsedFit, analyse, analyse_default, default_state, header, parse_fit};
pub use stats::{Dmg, Stats, UNIFORM};
