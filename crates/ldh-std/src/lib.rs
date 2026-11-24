//! The std modules and kernels as embedded `.ldh` sources, plus their tests.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability). The sources are compiled
//! in with `include_str!`, so a caller gets text, never a path to open.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

pub mod font;
pub mod reg;

/// A std module written in LoadHigh, which a game reaches with `use` and
/// its [`Module::path`] (05 ▸ Kernels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Module {
    /// `std.platformer`: 05 ▸ std.platformer ▸ The bodies.
    Platformer,
    /// `std.sound`, the sound service: 05-kernel-sequencer.md ▸ The module.
    Sound,
    /// `std.sequencer`, a step sequencer the program shapes:
    /// 05-kernel-sequencer.md ▸ The kernel. It uses `std.sound`.
    Sequencer,
    /// `std.grid`, cell maps and grid moves: 05 ▸ `std.grid` ▸ The bodies.
    Grid,
    /// `std.racer`, the pseudo-3D racer's road, view and driving:
    /// 05-kernel-racer.md ▸ The kernel.
    Racer,
    /// `std.bands`, raster bands' table entries: 05-kernel-racer.md ▸ The
    /// kernel, after its `std.bands` paragraph.
    Bands,
    /// `std.hw.gb.reg`, the DMG's I/O registers, each a `u8` place: 05 ▸
    /// The services, hardware layer and `std` side by side.
    Reg,
    /// `std.shmup`, bullets, patterns, weapons and the shield:
    /// 05-kernel-shmup.md ▸ The kernel.
    Shmup,
    /// `std.framing`, where the camera should be, as pure functions the
    /// program assigns `camera` from: 05 ▸ `std.framing` ▸ The bodies.
    Framing,
    /// `std.draw`, marks, shapes, a flood fill and playful tools over a
    /// canvas's built-ins: 05-kernel-draw.md ▸ The kernel.
    Draw,
    /// `std.wipes`, pattern tables for `show` bands: 05-kernel-rogue.md ▸
    /// `std.wipes`.
    Wipes,
    /// `std.bigsprite`, an actor whose picture is background tiles:
    /// 05-kernel-rogue.md ▸ `std.bigsprite`.
    Bigsprite,
}

impl Module {
    /// Every embedded module, in a fixed order.
    pub const ALL: [Module; 12] = [
        Module::Platformer,
        Module::Sound,
        Module::Sequencer,
        Module::Grid,
        Module::Racer,
        Module::Bands,
        Module::Reg,
        Module::Shmup,
        Module::Framing,
        Module::Draw,
        Module::Wipes,
        Module::Bigsprite,
    ];

    /// The dotted path a `use` names, as `std.platformer`.
    pub fn path(self) -> &'static str {
        match self {
            Module::Platformer => "std.platformer",
            Module::Sound => "std.sound",
            Module::Sequencer => "std.sequencer",
            Module::Grid => "std.grid",
            Module::Racer => "std.racer",
            Module::Bands => "std.bands",
            Module::Reg => "std.hw.gb.reg",
            Module::Shmup => "std.shmup",
            Module::Framing => "std.framing",
            Module::Draw => "std.draw",
            Module::Wipes => "std.wipes",
            Module::Bigsprite => "std.bigsprite",
        }
    }

    /// The name a game refers to its members by, the path's last part
    /// (`platformer.step`, `reg.scx`).
    pub fn name(self) -> &'static str {
        match self {
            Module::Platformer => "platformer",
            Module::Sound => "sound",
            Module::Sequencer => "sequencer",
            Module::Grid => "grid",
            Module::Racer => "racer",
            Module::Bands => "bands",
            Module::Reg => "reg",
            Module::Shmup => "shmup",
            Module::Framing => "framing",
            Module::Draw => "draw",
            Module::Wipes => "wipes",
            Module::Bigsprite => "bigsprite",
        }
    }

    /// The file name diagnostics report for the source, as `std/platformer.ldh`.
    pub fn file(self) -> &'static str {
        match self {
            Module::Platformer => "std/platformer.ldh",
            Module::Sound => "std/sound.ldh",
            Module::Sequencer => "std/sequencer.ldh",
            Module::Grid => "std/grid.ldh",
            Module::Racer => "std/racer.ldh",
            Module::Bands => "std/bands.ldh",
            Module::Reg => "std/reg.ldh",
            Module::Shmup => "std/shmup.ldh",
            Module::Framing => "std/framing.ldh",
            Module::Draw => "std/draw.ldh",
            Module::Wipes => "std/wipes.ldh",
            Module::Bigsprite => "std/bigsprite.ldh",
        }
    }

    /// The module's LoadHigh source.
    pub fn source(self) -> &'static str {
        match self {
            // Each is its design part's blocks, byte for byte
            // (tests/it/design_blocks.rs).
            Module::Platformer => include_str!("../std/platformer.ldh"),
            Module::Sound => include_str!("../std/sound.ldh"),
            Module::Sequencer => include_str!("../std/sequencer.ldh"),
            Module::Grid => include_str!("../std/grid.ldh"),
            Module::Racer => include_str!("../std/racer.ldh"),
            Module::Bands => include_str!("../std/bands.ldh"),
            Module::Reg => include_str!("../std/reg.ldh"),
            Module::Shmup => include_str!("../std/shmup.ldh"),
            Module::Framing => include_str!("../std/framing.ldh"),
            Module::Draw => include_str!("../std/draw.ldh"),
            Module::Wipes => include_str!("../std/wipes.ldh"),
            Module::Bigsprite => include_str!("../std/bigsprite.ldh"),
        }
    }

    /// The module a `use` path names, if it is embedded here.
    pub fn from_path(path: &str) -> Option<Module> {
        Module::ALL.into_iter().find(|m| m.path() == path)
    }
}

/// The std paths the design names (05 ▸ Kernels, 05 ▸ Hardware access)
/// whose sources this crate does not embed yet. A `use` of one is legal and
/// its members are not typed until it is embedded; a `use` of a path that is
/// neither here nor a [`Module`] names nothing (D-UNKNOWN-NAME).
/// std.topdown, std.blocks and std.ui have no designed bodies (rulings ▸
/// Seventy-second round; project/backlog.md); std.battle was retired by the
/// 2026-11-22 kernel audit (B1 (b)), so its path names nothing.
pub const UNEMBEDDED: [&str; 3] = ["std.topdown", "std.blocks", "std.ui"];
