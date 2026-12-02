//! A pure converter from image bytes (PNG or pixel text) to the interpreter's art.
//!
//! gbcli's `assets` op turns a game's images into tile data, tile maps and
//! shades; ldh-assets asks it to, which needs a process a browser cannot
//! spawn. [`convert`] makes the same [`ldh_interp::Art`] from the PNG
//! bytes alone (and a `dmg` override's), for exactly the shapes LoadHigh asks gbcli for (the `dmg`
//! target, every sheet cut in 8x16 objects, color art shaded by the
//! project's rule), and is held to gbcli's output byte for byte
//! (crates/ldh/tests/it/art_differential.rs). What it does not handle it
//! refuses by naming the file and the feature ([`ArtError`]), never by
//! falling back.
//!
//! Songs go through [`convert_songs`], which makes the packed blob
//! `ldh-music` plays from a `.uge` or song text with gbcli's own reader
//! (`gbcli-music`, no piano roll, so wasm32 builds), held to gbcli's `song`
//! op in crates/ldh/tests/it/song_differential.rs.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no
//! threads and no wall clock (design part 07 ▸ Portability), so it builds
//! for `wasm32-unknown-unknown`. A host reads the files and passes their
//! bytes in a [`Request`].

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod convert;
mod error;
mod fonts;
pub mod inflate;
mod pad;
pub mod png;
mod raster;
mod read;
mod request;
mod shading;
mod sheet;
mod songs;
mod tiles;

pub use convert::convert;
pub use error::ArtError;
pub use raster::Raster;
pub use request::{FontIn, FramePad, ImageIn, Override, PaletteEntry, PaletteIn, Request, SongIn};
pub use songs::convert_songs;
