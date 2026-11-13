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

/// A std module written in LoadHigh, which a game reaches with `use` and
/// its [`Module::path`] (05 ▸ Kernels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Module {
    /// `std.platformer`: 05 ▸ std.platformer ▸ The bodies.
    Platformer,
    /// `std.sound`, the sound service: 05-kernel-sequencer.md ▸ The module.
    Sound,
    /// `std.sequencer`, the music app's kernel: 05-kernel-sequencer.md ▸
    /// The kernel. It uses `std.sound`.
    Sequencer,
    /// `std.grid`, cell maps and grid moves: 05 ▸ `std.grid` ▸ The bodies.
    Grid,
    /// `std.racer`, the pseudo-3D racer's road, view and driving:
    /// 05-kernel-racer.md ▸ The kernel.
    Racer,
}

impl Module {
    /// Every embedded module, in a fixed order.
    pub const ALL: [Module; 5] = [
        Module::Platformer,
        Module::Sound,
        Module::Sequencer,
        Module::Grid,
        Module::Racer,
    ];

    /// The dotted path a `use` names, as `std.platformer`.
    pub fn path(self) -> &'static str {
        match self {
            Module::Platformer => "std.platformer",
            Module::Sound => "std.sound",
            Module::Sequencer => "std.sequencer",
            Module::Grid => "std.grid",
            Module::Racer => "std.racer",
        }
    }

    /// The name a game refers to its members by, the path's last part
    /// (`platformer.step`).
    pub fn name(self) -> &'static str {
        match self {
            Module::Platformer => "platformer",
            Module::Sound => "sound",
            Module::Sequencer => "sequencer",
            Module::Grid => "grid",
            Module::Racer => "racer",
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
        }
    }

    /// The module's LoadHigh source.
    pub fn source(self) -> &'static str {
        match self {
            Module::Platformer => include_str!("../std/platformer.ldh"),
            // These are their design parts' blocks, byte for byte
            // (tests/it/design_blocks.rs).
            Module::Sound => include_str!("../std/sound.ldh"),
            Module::Sequencer => include_str!("../std/sequencer.ldh"),
            Module::Grid => include_str!("../std/grid.ldh"),
            Module::Racer => include_str!("../std/racer.ldh"),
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
pub const UNEMBEDDED: [&str; 7] = [
    "std.topdown",
    "std.shmup",
    "std.battle",
    "std.blocks",
    "std.ui",
    "std.bands",
    "std.hw.gb.reg",
];
