//! The asset manifest: resolves names to files, computes handles and calls
//! gbcli for conversion.
//!
//! A host crate: one of the four that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability). [`plan`] (ldh-plan's, re-exported) reads a
//! game's declarations into gbcli's manifest; [`convert`] runs gbcli's `assets` op on it and
//! hands the interpreter its [`ldh_interp::Art`], each sheet's short
//! frames padded first by [`pad`] and each sprite sheet's color indices
//! made its shades after (`shade`, question 886 (a)); [`parts`] composes each parted
//! sprite's sheets into its store, slots and index; [`png`] writes the interpreter's
//! framebuffer as `ldh run --shot` does; [`sheets`] hands the lowering
//! the converted sprite sheets as `ldh build` places them, and
//! [`pictures`] the converted pictures a `blit` draws, [`tilesets`] each
//! tileset's tiles by kind, [`strips`] each tileset's strip size from its PNG's header, and [`palettes`]
//! each palette's BGP byte a `bg.pal` write stores — built by
//! [`shade_table`] from gbcli's per-color answer, a palette gray its
//! shade whatever the rule (question 993).
//! [`convert_pure`] makes the same art from the plan's files with no gbcli,
//! by ldh-art.

mod convert;
mod fonts;
pub mod pad;
mod palettes;
mod part_shift;
pub mod parts;
mod pictures;
pub mod png;
mod pure;
mod shade;
mod shade_table;
mod sheets;
mod songs;
mod strips;
mod tilesets;

pub use convert::{AssetError, convert};
pub use fonts::{fonts, variable_fonts};
pub use ldh_plan::{
    Pad, Plan, PlannedImage, PlannedPalette, PlannedSong, SONG_EXTENSIONS, SongFile, plan,
};
pub use palettes::palettes;
pub use pictures::pictures;
pub use pure::{convert_pure, convert_songs_pure};
pub use shade_table::color_hex;
pub use sheets::sheets;
pub use songs::songs;
pub use strips::strip_sizes;
pub use tilesets::tilesets;
