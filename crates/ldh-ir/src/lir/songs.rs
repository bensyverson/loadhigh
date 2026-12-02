//! The songs a program declares, and what the host converts them to
//! (project/2026-11-21-song-path.md ▸ Decisions 1 and 2): hUGEDriver plays
//! each from its RGBDS source, which gbcli's `song` op writes and the build
//! assembles beside the program's own, so a song is a source file, not
//! data the lowering places.

use serde::{Deserialize, Serialize};

/// A declared `song`, in declaration order: its index is the song's
/// number on the ROM.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    pub name: String,
}

impl Song {
    /// The memory symbol that reserves hUGEDriver's WRAM in a program with
    /// a song: the lowering places it, and ldh-gb pins the driver's
    /// "Playback variables" section at its address instead of labeling it
    /// (hugedriver.rs ▸ sources), so the layout holds the driver's bytes
    /// and the linker never has to find a gap for them.
    pub const DRIVER_WRAM: &'static str = "hUGEDriver";

    /// The bytes of hUGEDriver's "Playback variables" section: its labels
    /// from `order_cnt` to `end_zero`.
    pub const DRIVER_WRAM_BYTES: u16 = 100;

    /// The label hUGEDriver's `hUGE_init` takes for song `name`, which
    /// scopes every other label of its source: `song_NAME`, as gbcli's
    /// `build` names a song file's (a LoadHigh name is already a symbol).
    pub fn descriptor_of(name: &str) -> String {
        format!("song_{name}")
    }

    /// Every symbol the source gbcli writes for song `name` exports, so
    /// another file's symbol of one of these names fails at link (08
    /// Revision 1389, D-SONG-SYMBOL): the descriptor and the `_TIMER` and
    /// `_TMA` constants beside it (gbcli crates/music/src/asm.rs ▸
    /// rgbds_asm). Its routines' labels are global but not exported.
    pub fn symbols_of(name: &str) -> [String; 3] {
        let d = Song::descriptor_of(name);
        let (timer, tma) = (format!("{d}_TIMER"), format!("{d}_TMA"));
        [d, timer, tma]
    }

    /// The section that holds song `name`'s data, one `ROMX` section, so a
    /// song must fit one 16 KB bank (gbcli crates/music/src/asm.rs ▸
    /// rgbds_asm: `SECTION "<descriptor> Song Data", ROMX`).
    pub fn data_section_of(name: &str) -> String {
        format!("{} Song Data", Song::descriptor_of(name))
    }

    pub fn descriptor(&self) -> String {
        Song::descriptor_of(&self.name)
    }
}

/// A song as the host converted it: the declaration's name and the RGBDS
/// source gbcli's `song` op answered under [`Song::descriptor_of`], and
/// its packed blob.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongArt {
    pub name: String,
    pub asm: String,
    /// gbcli's packed blob of the same song: the bytes the driver reads,
    /// every pointer an offset from the first, for the Rust driver
    /// (ldh-music). The ROM build does not use it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blob: Vec<u8>,
}

/// One more source file of a build, beside the program's own assembly:
/// its path relative to the build's project folder (`src/…` assembled,
/// `include/…` included), and its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsmSource {
    pub path: String,
    pub text: String,
}

/// What a `music` statement does (04 §7a ▸ Music, Revision 1369).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MusicOp {
    /// `music e`: the song whose number (its declaration's place, from 1)
    /// the operand holds; continued when it is already the current song.
    Play(crate::lir::Operand),
    Pause,
    Rewind,
    Stop,
}
