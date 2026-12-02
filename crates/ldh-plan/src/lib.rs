//! A game's asset declarations as the manifest and the request a converter
//! takes.
//!
//! [`plan`] reads a program's `sprite`, `tiles`, `picture`, `font`,
//! `palette` and `shade` declarations into the manifest gbcli's `assets`
//! op converts, each image under a name of the plan's own. [`request`]
//! turns a plan and the bytes of the files it names into the
//! [`ldh_art::Request`] the pure converter takes. A core crate (design
//! part 07 ▸ Portability): it reads no file and spawns nothing, so a
//! browser host builds a request from a program without gbcli, handing in
//! the bytes it holds.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod plan;
mod request;

pub use plan::{
    Pad, Plan, PlannedImage, PlannedPalette, PlannedSong, SONG_EXTENSIONS, SongFile, plan,
};
pub use request::{RequestError, request};
