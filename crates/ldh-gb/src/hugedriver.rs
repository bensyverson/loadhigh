//! hUGEDriver, linked only when the program declares a `song` (04 §7a ▸
//! Music; 06 ▸ Memory layout; project/2026-11-21-song-path.md ▸ Decisions
//! 2): the vendored driver (`hugedriver/`, its provenance in SOURCE) and
//! each song's RGBDS source, which the host converted (ldh-assets
//! songs.rs), as sources of their own beside the program's assembly. Each
//! is its own unit, so the driver's and the songs' unexported labels
//! (`order1`, `waves`, `row`) never meet the program's.
//!
//! The driver keeps its WRAM in a floating `WRAM0` section ("Playback
//! variables", [`WRAM_BYTES`]), which the linker places in a gap no
//! section of the program's fixed layout holds; `ldh budget` counts it as
//! the `hUGEDriver` contributor (wram.rs). Its code is a `ROM0` section
//! ("Sound Driver"), each song's data a `ROMX` one.

use ldh_ir::lir::{AsmSource, Program, Song, SongArt};

use crate::Rom0Overflow;

use crate::EmitError;

/// The driver's files at their paths in the build's project: the driver
/// assembled from `src/`, its includes under `include/`, where it includes
/// them from (`include "include/hUGE.inc"`) and where a song's own
/// `include "hUGE.inc"` finds them on the include path. `hardware.inc` is
/// LoadHigh's, the registers the driver names (hugedriver/SOURCE).
pub const FILES: [(&str, &str); 4] = [
    (
        "src/hUGEDriver.asm",
        include_str!("hugedriver/hUGEDriver.asm"),
    ),
    ("include/hUGE.inc", include_str!("hugedriver/hUGE.inc")),
    (
        "include/hUGE_note_table.inc",
        include_str!("hugedriver/hUGE_note_table.inc"),
    ),
    (
        "include/hardware.inc",
        include_str!("hugedriver/hardware.inc"),
    ),
];

/// The driver's start: `hl` holds a song's descriptor
/// ([`ldh_ir::lir::Song::descriptor`]). It zeroes the mute mask; it must
/// not run while [`DOSOUND`] can.
pub const INIT: &str = "hUGE_init";

/// The driver's tick: one row step of the song `INIT` started.
pub const DOSOUND: &str = "hUGE_dosound";

/// The driver's mute mask, one byte in work RAM: bit `n` set leaves voice
/// `n + 1` alone. The runtime writes the byte itself (04 §7a).
pub const MUTE_MASK: &str = "_hUGE_mute_mask";

/// The bytes of the driver's WRAM section, "Playback variables":
/// hUGEDriver.asm's labels from `order_cnt` to `end_zero`.
pub const WRAM_BYTES: u32 = 100;

/// The sources a build of `p` links beside its assembly: none for a
/// program with no `song`; else the driver's [`FILES`], then each declared
/// song's source from `songs` (the host's conversions, by name) as
/// `src/song_N_NAME.asm` (N the song's number, from 1, so two names that
/// differ only in case are two files on a case-insensitive file system),
/// in declaration order. A declared song with no
/// conversion is a host defect.
pub fn sources(p: &Program, songs: &[SongArt]) -> Result<Vec<AsmSource>, EmitError> {
    if p.songs.is_empty() {
        return Ok(Vec::new());
    }
    let mut out: Vec<AsmSource> = FILES
        .iter()
        .map(|(path, text)| AsmSource {
            path: (*path).to_owned(),
            text: (*text).to_owned(),
        })
        .collect();
    for (index, song) in p.songs.iter().enumerate() {
        let art = songs
            .iter()
            .find(|a| a.name == song.name)
            .ok_or_else(|| EmitError::Lir(format!("song {} has no converted source", song.name)))?;
        out.push(AsmSource {
            path: format!("src/song_{}_{}.asm", index + 1, song.name),
            text: art.asm.clone(),
        });
    }
    Ok(out)
}

/// The song whose data section RGBDS refused as bigger than one 16 KB
/// bank, with the bytes it reached, if `o` is such a refusal (review rv245
/// F5): the song's own problem, whatever the cartridge, since its data is
/// one `ROMX` section ([`Song::data_section_of`]). A placement the linker
/// could not make is the game's, not one song's.
pub fn oversized_song<'p>(p: &'p Program, o: &Rom0Overflow) -> Option<(&'p str, u32)> {
    let (Rom0Overflow::Section { section, bytes } | Rom0Overflow::Bank { section, bytes }) = o
    else {
        return None;
    };
    p.songs
        .iter()
        .find(|s| Song::data_section_of(&s.name) == *section)
        .map(|s| (s.name.as_str(), *bytes))
}
