//! Lowers the typed AST to LIR (design part 06 ▸ LIR): the static memory
//! layout, trail shapes and records, the compiled walk per scene and per
//! kind, `emit` dispatches with their raise rules, and each script as
//! blocks; and the layout map the oracle reads (06 ▸ The target seam).
//! Machine facts come from ldh-target's profile only.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod alias;
mod analysis;
mod angles;
mod anims;
mod animtiles;
mod any_arrays;
mod array_args;
mod array_rules;
mod arrays;
mod await_fade;
mod bg_pal;
mod blits;
mod block_copies;
mod branch_sites;
mod branch_trails;
mod calls;
mod camera;
mod canvases;
mod chains;
mod clears;
mod code;
mod code_flow;
mod code_waits;
mod compare;
mod composite;
mod computed_copies;
mod crossing;
mod cuts;
mod dyn_says;
mod edit_logs;
mod effects;
mod ends;
mod equality;
mod error;
mod expr;
mod field_defaults;
mod finally_stmts;
mod finals;
mod fixed_mul;
mod fold;
mod fold_fn;
mod for_arrays;
mod frames;
mod glyphs;
mod held;
mod indexed;
mod kernel_words;
mod kills;
mod layout_map;
mod live_callables;
mod map_args;
mod maps;
mod matches;
mod memory;
mod min_max;
mod model;
mod named_sites;
mod naming;
mod operands;
mod overrun;
mod parts;
mod payloads;
mod picked_waits;
mod pinned;
mod placed;
mod places;
mod played;
mod points;
mod power_on;
mod power_on_maps;

mod pool_params;
mod pool_values;
mod program;
mod protocols;
mod races;
mod rand_streams;
mod ranges;
mod raster;
mod raster_fill;
mod reach;
mod recycle_refs;
mod recycles;
mod refs;
mod repeats;
mod rings;
mod routines;
mod run_scenes;
mod saves;
mod say_waits;
mod scene_maps;
mod scratch_args;
mod script_refs;
mod seamless;
mod seamless_streams;
mod settings;
mod sfx_handles;
mod shares;
mod shifts;
mod slot_groups;
mod snapshots;
mod songs;
mod spawn_args;
mod spawn_params;
mod spawn_values;
mod spills;
mod sprite_cycle;
mod sprite_looks;
mod sprites;
mod stamps;
mod statics;
mod stmts;
mod stored_says;
mod stream;
mod table_rows;
mod tasks;
mod tear;
mod text;
mod text_box;
mod text_elems;
mod text_menus;
mod text_run;
mod text_statics;
mod text_store;
mod text_targets;
mod text_waits;
mod ticks;
mod trail_code;
mod unions;
mod var_says;
mod wait_slots;

mod trail_frames;
mod values;
mod vectors;
mod voices;
mod waits;
mod walk;
mod written;

pub use error::{LowerError, WramHalf, WramOverrun};
pub use layout_map::{layout_map, path_in_scene};
pub use seamless_streams::{SeamlessStream, seamless_streams};
pub use sprite_looks::holds;
/// WRAM's placement, for its tests (rv197_probes.rs).
#[doc(hidden)]
pub use statics::{Pages, place_whole};
/// Whether a field default can run a proc, and what a block's calls
/// reach, for their tests (pinned.rs; reach.rs).
#[doc(hidden)]
pub use {pinned::effectful_defaults, reach::reached_callables};

use ldh_ir::lir;

/// Lowers a checked program to LIR (06 ▸ Stages 4): the static layout,
/// each trail's shape and record, the compiled walk per scene and per
/// kind, the dispatches and their raise rules, and every script as
/// blocks. A program the checker refused is [`LowerError::NotRunnable`].
pub fn lower(checked: &ldh_check::Checked<'_>) -> Result<lir::Program, LowerError> {
    program::lower(checked, &HostArt::default())
}

/// [`lower`] with the sprites' converted art, which a host made (07 ▸
/// Portability: the lowering reads no file): each kind whose sheet is in
/// `art` is drawn by phase 6, its tiles placed in video memory past the
/// game font's (09 ▸ Shared types across the seam); a kind whose sheet is
/// not draws nothing, as on the interpreter.
pub fn lower_with_art(
    checked: &ldh_check::Checked<'_>,
    art: &[lir::SheetArt],
) -> Result<lir::Program, LowerError> {
    program::lower(
        checked,
        &HostArt {
            sheets: art,
            ..HostArt::default()
        },
    )
}

/// [`lower_with_art`] with each parted sprite's composed art (ldh-assets'
/// `parts`), whose slots then stream under the sprite's look (04 §7 ▸
/// Sprite parts); `art` holds each one's slots as its sheet
/// (ldh-assets' `sheets`).
pub fn lower_with_parts(
    checked: &ldh_check::Checked<'_>,
    art: &[lir::SheetArt],
    parts: &[lir::PartsArt],
) -> Result<lir::Program, LowerError> {
    program::lower(
        checked,
        &HostArt {
            sheets: art,
            parts,
            ..HostArt::default()
        },
    )
}

/// [`lower_with_parts`] with each picture's converted art (ldh-assets'
/// `pictures`), whose tiles a `blit` then numbers (04 §7; blits.rs); a
/// picture whose art is not given shows the blank tile, as on the
/// interpreter.
pub fn lower_with_pictures(
    checked: &ldh_check::Checked<'_>,
    art: &[lir::SheetArt],
    parts: &[lir::PartsArt],
    pictures: &[lir::PictureArt],
) -> Result<lir::Program, LowerError> {
    program::lower(
        checked,
        &HostArt {
            sheets: art,
            parts,
            pictures,
            ..HostArt::default()
        },
    )
}

/// What a host converted for the lowering (07 ▸ Portability: the
/// lowering reads no file): each sprite's sheet, each parted sprite's
/// store, each picture, each font's glyphs, each palette's BGP byte and
/// each tileset's tiles.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostArt<'h> {
    pub sheets: &'h [lir::SheetArt],
    pub parts: &'h [lir::PartsArt],
    pub pictures: &'h [lir::PictureArt],
    pub fonts: &'h [lir::FontArt],
    pub palettes: &'h [lir::PaletteArt],
    /// Each tileset's art, whose tiles the ROM loads at power-on.
    pub tilesets: &'h [lir::TilesetArt],
}

/// [`lower`] with everything a host converted.
pub fn lower_with_host(
    checked: &ldh_check::Checked<'_>,
    host: &HostArt<'_>,
) -> Result<lir::Program, LowerError> {
    program::lower(checked, host)
}

/// The most a task's copies may repeat before its body is shared by its
/// trail's awaits (2026-11-22-task-sharing.md): a (task, trail) pair is
/// shared when one copy's ops and blocks, times its sites past the first,
/// reach this. 8 × ldh-opt's `INLINE_OPS`; only the RPG's `msg` crosses.
pub const SHARE_OPS: usize = 128;

/// The lowering's own choices a caller may set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// [`SHARE_OPS`] by default; 0 shares every task awaited at two sites
    /// or more on one trail (for tests), `usize::MAX` none.
    pub share_ops: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            share_ops: SHARE_OPS,
        }
    }
}

/// [`lower_with_host`] with `options` in place of the defaults.
pub fn lower_with_options(
    checked: &ldh_check::Checked<'_>,
    host: &HostArt<'_>,
    options: &Options,
) -> Result<lir::Program, LowerError> {
    program::lower_with(checked, host, options)
}

/// [`lower_with_pictures`] with each declared font's converted glyphs
/// (ldh-assets' `fonts`), whose tiles the ROM loads at their glyph
/// numbers (04 §7 ▸ Fonts in text); a font whose art is not given loads
/// none; the built-in game font's tiles are ldh-std's.
pub fn lower_with_fonts(
    checked: &ldh_check::Checked<'_>,
    art: &[lir::SheetArt],
    parts: &[lir::PartsArt],
    pictures: &[lir::PictureArt],
    fonts: &[lir::FontArt],
) -> Result<lir::Program, LowerError> {
    program::lower(
        checked,
        &HostArt {
            sheets: art,
            parts,
            pictures,
            fonts,
            palettes: &[],
            tilesets: &[],
        },
    )
}
