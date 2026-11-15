//! The asset manifest: resolves names to files, computes handles and calls
//! gbcli for conversion.
//!
//! A host crate: one of the four that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability). [`plan`] reads a game's declarations
//! into gbcli's manifest; [`convert`] runs gbcli's `assets` op on it and
//! hands the interpreter its [`ldh_interp::Art`], each sheet's short
//! frames padded first by [`pad`]; [`png`] writes the interpreter's
//! framebuffer as `ldh run --shot` does; [`sheets`] hands the lowering
//! the converted sprite sheets as `ldh build` places them.

mod convert;
pub mod pad;
mod plan;
pub mod png;
mod sheets;

pub use convert::{AssetError, convert};
pub use plan::{Pad, Plan, PlannedImage, plan};
pub use sheets::sheets;
