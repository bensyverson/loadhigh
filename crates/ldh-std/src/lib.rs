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
}

impl Module {
    /// Every embedded module, in a fixed order.
    pub const ALL: [Module; 3] = [Module::Platformer, Module::Sound, Module::Sequencer];

    /// The dotted path a `use` names, as `std.platformer`.
    pub fn path(self) -> &'static str {
        match self {
            Module::Platformer => "std.platformer",
            Module::Sound => "std.sound",
            Module::Sequencer => "std.sequencer",
        }
    }

    /// The name a game refers to its members by, the path's last part
    /// (`platformer.step`).
    pub fn name(self) -> &'static str {
        match self {
            Module::Platformer => "platformer",
            Module::Sound => "sound",
            Module::Sequencer => "sequencer",
        }
    }

    /// The file name diagnostics report for the source, as `std/platformer.ldh`.
    pub fn file(self) -> &'static str {
        match self {
            Module::Platformer => "std/platformer.ldh",
            Module::Sound => "std/sound.ldh",
            Module::Sequencer => "std/sequencer.ldh",
        }
    }

    /// The module's LoadHigh source.
    pub fn source(self) -> &'static str {
        match self {
            Module::Platformer => include_str!("../std/platformer.ldh"),
            // These two are 05-kernel-sequencer.md's blocks, byte for byte
            // (tests/design_blocks.rs).
            Module::Sound => include_str!("../std/sound.ldh"),
            Module::Sequencer => include_str!("../std/sequencer.ldh"),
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
pub const UNEMBEDDED: [&str; 8] = [
    "std.grid",
    "std.topdown",
    "std.shmup",
    "std.battle",
    "std.blocks",
    "std.ui",
    "std.bands",
    "std.hw.gb.reg",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_use_path_finds_its_module_and_no_other() {
        assert_eq!(
            Module::from_path("std.platformer"),
            Some(Module::Platformer)
        );
        assert_eq!(Module::from_path("std.sound"), Some(Module::Sound));
        assert_eq!(Module::from_path("std.sequencer"), Some(Module::Sequencer));
        assert_eq!(Module::from_path("std.grid"), None);
        assert_eq!(Module::from_path("platformer"), None);
        assert_eq!(Module::from_path("sound"), None);
    }

    #[test]
    fn a_path_05_names_but_this_crate_does_not_embed_is_listed_and_no_module() {
        assert!(UNEMBEDDED.contains(&"std.grid"));
        assert!(UNEMBEDDED.contains(&"std.hw.gb.reg"));
        for path in UNEMBEDDED {
            assert_eq!(Module::from_path(path), None, "{path}");
        }
    }

    #[test]
    fn every_module_names_itself_by_its_path_and_file() {
        for m in Module::ALL {
            let last = m.path().rsplit('.').next().unwrap();
            assert_eq!(m.name(), last);
            assert_eq!(m.file(), format!("std/{last}.ldh"));
        }
    }

    #[test]
    fn the_platformer_source_is_05s_bodies() {
        let src = Module::Platformer.source();
        assert!(src.starts_with("// std.platformer, edition 1."));
        for item in [
            "record Body {",
            "record State {",
            "record TileCell {",
            "record Hit {",
            "proc control(",
            "proc step(",
            "fn solid_at(",
            "fn span_cells(",
        ] {
            assert!(src.contains(item), "no `{item}`");
        }
    }
}
