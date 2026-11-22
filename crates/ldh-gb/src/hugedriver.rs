//! hUGEDriver, linked only when the program declares a `song` (04 §7a ▸
//! Music; 06 ▸ Memory layout; project/2026-11-21-song-path.md ▸ Decisions
//! 2): the vendored driver (`hugedriver/`, its provenance in SOURCE) and
//! each song's RGBDS source, which the host converted (ldh-assets
//! songs.rs), as sources of their own beside the program's assembly. Each
//! is its own unit, so the driver's and the songs' unexported labels
//! (`order1`, `waves`, `row`) never meet the program's.
//!
//! The driver keeps its WRAM in one section, "Playback variables"
//! ([`WRAM_BYTES`]), which the vendored file leaves floating in `WRAM0`.
//! The lowering reserves those bytes in the program's layout
//! ([`Song::DRIVER_WRAM`], leaf ce0yMA; 06 ▸ Memory layout, Revision
//! 1430), and [`sources`] pins the section at the reserve, as WRAM0 or
//! WRAMX bank 1 wherever it lies, the one line of the vendored text it
//! changes, so the linker never has to find a gap for it (a full WRAM0
//! left none in the RPG). `ldh budget` counts the reserve as the
//! `hUGEDriver` contributor (wram.rs). Its code is a `ROM0` section
//! ("Sound Driver"), each song's data a `ROMX` one. In a banked game the
//! code and every song's data share one bank where they fit one
//! ([`placed_sources`]; patterns.md Errata 431): the driver runs only
//! with a song's bank mapped, so ROM0 need not hold it.

use ldh_ir::lir::{AsmSource, Program, Song, SongArt};

use crate::Rom0Overflow;
use crate::banks::{BankPlan, Place, Unit};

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

/// The driver's code section in the vendored source, `ROM0` as vendored;
/// a banked game's plan may give it a bank beside the songs
/// ([`placed_sources`]).
pub const CODE_SECTION: &str = "Sound Driver";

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
pub const WRAM_BYTES: u32 = Song::DRIVER_WRAM_BYTES as u32;

/// The vendored driver's line for its WRAM section, which [`sources`]
/// pins at the layout's reserve.
const FLOATING_WRAM: &str = "SECTION \"Playback variables\", WRAM0\n";

/// The driver's source with its WRAM section pinned at `p`'s reserve
/// ([`Song::DRIVER_WRAM`]); a program with no reserve, or one not of the
/// driver's bytes, is refused by name.
fn pinned_driver(p: &Program) -> Result<String, EmitError> {
    let name = Song::DRIVER_WRAM;
    let reserve = p
        .memory
        .symbol(name)
        .filter(|s| s.bytes == Song::DRIVER_WRAM_BYTES)
        .ok_or_else(|| {
            EmitError::Lir(format!(
                "no {name} of {} bytes for hUGEDriver's WRAM",
                Song::DRIVER_WRAM_BYTES
            ))
        })?;
    let text = FILES[0].1;
    if text.matches(FLOATING_WRAM).count() != 1 {
        return Err(EmitError::Lir(
            "the vendored hUGEDriver.asm has no one floating WRAM section to pin".into(),
        ));
    }
    let pinned = format!(
        "SECTION \"Playback variables\", {}\n",
        crate::wram(reserve.address)
    );
    Ok(text.replacen(FLOATING_WRAM, &pinned, 1))
}

/// The sources a build of `p` links beside its assembly: none for a
/// program with no `song`; else the driver's [`FILES`] (the driver's WRAM
/// section pinned at the layout's reserve), then each declared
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
    out[0].text = pinned_driver(p)?;
    for (index, song) in p.songs.iter().enumerate() {
        let art = songs
            .iter()
            .find(|a| a.name == song.name)
            .ok_or_else(|| EmitError::Lir(format!("song {} has no converted source", song.name)))?;
        out.push(AsmSource {
            path: song_path(index, &song.name),
            text: art.asm.clone(),
        });
    }
    Ok(out)
}

/// `sources` (from [`sources`]) for the build of `p` that `plan` places:
/// where the plan gives the driver and the songs one bank
/// ([`Unit::Music`]; patterns.md Errata 431), the driver's code section
/// and each song's data section pinned to it, one line of each file;
/// else as they were. A file without its one section line is refused.
pub fn placed_sources(
    p: &Program,
    sources: &[AsmSource],
    plan: &BankPlan,
) -> Result<Vec<AsmSource>, EmitError> {
    let Place::Bank(bank) = plan.place(Unit::Music) else {
        return Ok(sources.to_vec());
    };
    let pin = |text: &str, section: &str, kind: &str| -> Result<String, EmitError> {
        let line = format!("SECTION \"{section}\", {kind}\n");
        if text.matches(&line).count() != 1 {
            return Err(EmitError::Lir(format!(
                "no one `{}` line to pin to bank {bank}",
                line.trim_end()
            )));
        }
        let pinned = format!("SECTION \"{section}\", ROMX, BANK[{bank}]\n");
        Ok(text.replacen(&line, &pinned, 1))
    };
    let mut out = sources.to_vec();
    for source in &mut out {
        if source.path == FILES[0].0 {
            source.text = pin(&source.text, CODE_SECTION, "ROM0")?;
        }
    }
    for (index, song) in p.songs.iter().enumerate() {
        let path = song_path(index, &song.name);
        let source = out
            .iter_mut()
            .find(|s| s.path == path)
            .ok_or_else(|| EmitError::Lir(format!("no source {path}")))?;
        source.text = pin(&source.text, &Song::data_section_of(&song.name), "ROMX")?;
    }
    Ok(out)
}

/// Song number `index` (from 0) named `name`'s source in the build's
/// project.
fn song_path(index: usize, name: &str) -> String {
    format!("src/song_{}_{name}.asm", index + 1)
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
