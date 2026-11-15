//! The asset manifest: resolves names to files, computes handles and calls
//! gbcli for conversion.
//!
//! A host crate: one of the three that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability). [`plan`] reads a game's declarations
//! into gbcli's manifest; [`convert`] runs gbcli's `assets` op on it and
//! hands the interpreter its [`ldh_interp::Art`]; [`png`] writes the
//! interpreter's framebuffer as `ldh run --shot` does.

mod convert;
mod plan;
pub mod png;

pub use convert::{AssetError, convert};
pub use plan::{Plan, plan};
