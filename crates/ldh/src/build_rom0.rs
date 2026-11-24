//! `ldh build`'s refusal of a program whose code and data pass ROM0 and
//! bank 1 (06 ▸ Banking; patterns.md Errata 44) and cannot be banked (a
//! `rom: 32k` game, or an MBC5 game with a section bigger than one bank,
//! whose banked measuring build does not link: build_banks.rs): RGBDS's refusal read by ldh-gb
//! ([`ldh_gb::rom0_overflow`]), the size measured by a second build with
//! the sections in ROMX ([`ldh_gb::measuring_asm`], [`ldh_gb::rom_use`]),
//! and the error naming the size, its bytes by class (code, tables, tiles)
//! and the limit, and the `.ldh` line of a section too big by itself. The
//! measuring build runs only after a build failed so.
//!
//! Under MBC5 the limit is the backend's, `unsupported` (exit 5). Under
//! `rom: 32k` it is the cartridge's, so a size past it is the program's
//! D-ROM-32K-OVERFLOW, `build_failed` (exit 4), at the manifest (leaf
//! U88aro; rulings ▸ Eighty-fourth round 6).

use std::path::Path;

use ldh_diag::Code;
use ldh_gb::{FIXED_BYTES, Rom0Overflow, Rom0Size, RomUse};
use ldh_gbcli::{BuildError, HarnessError};
use ldh_help::ErrorCode;
use ldh_ir::lir::{AsmSource, RomLayout};

use crate::error::CliError;
use crate::measure::thousands;

/// The ROM0 overflow a failed build reports, if it reports one.
pub(crate) fn overflow(
    made: &Result<gbcli_protocol::BuildMade, BuildError>,
) -> Option<Rom0Overflow> {
    match made {
        Err(BuildError::Harness(HarnessError::Gbcli { error, .. })) => {
            ldh_gb::rom0_overflow(&error.message)
        }
        _ => None,
    }
}

/// What the measuring build found: the bytes `asm` takes (`true`: the
/// whole game; `false`: at least that many, a section RGBDS stopped), and
/// the whole game's bytes by class where it linked.
struct Measured {
    size: Option<(u32, bool)>,
    by_class: Option<RomUse>,
}

/// The measuring build of `measuring` (an assembly ldh-gb rewrote for
/// it) in `work`, with `sources` beside it (a song's, hUGEDriver's), so
/// the size it measures is the game's whole.
fn measure(gbcli: &Path, work: &Path, measuring: &str, sources: &[AsmSource]) -> Measured {
    let rom = work.join("measure.gb");
    let made = ldh_gbcli::build_asm_with(gbcli, work, measuring, sources, &rom);
    let none = Measured {
        size: None,
        by_class: None,
    };
    match made {
        Ok(_) => {
            let Ok(map) = std::fs::read_to_string(rom.with_extension("map")) else {
                return none;
            };
            let by_class = ldh_gb::rom_use(&map);
            let total = by_class
                .map(|u| u.total())
                .or_else(|| ldh_gb::rom_bytes_used(&map));
            Measured {
                size: total.map(|n| (n, true)),
                by_class,
            }
        }
        Err(_) => match overflow(&made) {
            Some(Rom0Overflow::Section { bytes, .. }) => Measured {
                size: Some((bytes, false)),
                by_class: None,
            },
            _ => none,
        },
    }
}

/// Where the program's diagnostic about its cartridge stands: its
/// manifest, `file:line:col`, or the first file's start.
pub(crate) struct ManifestAt(pub String);

/// The refusal of the game at `path`, whose assembly `asm` (with
/// `sources` beside it) overflowed ROM0 as `o` says, for cartridge
/// `layout` declared at `at`; the measuring build, if one is needed, runs
/// in `work`.
pub(crate) fn refusal(
    path: &str,
    (layout, at): (RomLayout, &ManifestAt),
    gbcli: &Path,
    work: &Path,
    (asm, sources): (&str, &[AsmSource]),
    o: &Rom0Overflow,
) -> CliError {
    let section = match o {
        Rom0Overflow::Section { section, .. } | Rom0Overflow::Bank { section, .. } => {
            ldh_gb::section_source(&format!("\"{section}\""))
        }
        Rom0Overflow::Placement { .. } => None,
    };
    let measured = match o {
        Rom0Overflow::Section { bytes, .. } => Measured {
            size: Some((*bytes, false)),
            by_class: None,
        },
        Rom0Overflow::Bank { bytes, .. } => {
            if layout != RomLayout::Plain32k {
                // ROMX banks hold no more than ROM0, so this one links flat.
                let flat = measure(gbcli, work, &ldh_gb::flat_measuring_asm(asm), sources);
                return bank_refusal(path, section.as_ref(), *bytes, &flat);
            }
            // A `rom: 32k` game's assembly is already flat (it names no
            // mapper), so a flat build would be the one gbcli's one-bank
            // link just failed (review rv150 F2): no total is known, but
            // this section alone takes `bytes` and the rest does not fit
            // beside it.
            let (place, owner) = section.as_ref().map_or_else(
                || (at.0.clone(), "a section".to_owned()),
                |s| (format!("{}:{}", s.file, s.line), s.owner.clone()),
            );
            let args = [
                ("section", owner),
                ("bytes", thousands(u64::from(*bytes))),
                ("limit", thousands(u64::from(FIXED_BYTES))),
            ];
            return cartridge_full(&place, Code::Rom32kOverflow.also_templates()[1], &args);
        }
        Rom0Overflow::Placement { .. } => {
            measure(gbcli, work, &ldh_gb::measuring_asm(asm), sources)
        }
    };
    let limit = thousands(u64::from(FIXED_BYTES));
    let size = ldh_gb::rom0_size(measured.size);
    if layout == RomLayout::Plain32k {
        match (size, measured.by_class) {
            (Rom0Size::Past(n), Some(u)) => {
                let args = [
                    ("total", thousands(u64::from(n))),
                    ("limit", limit),
                    ("code", thousands(u64::from(u.code))),
                    ("tables", thousands(u64::from(u.tables))),
                    ("tiles", thousands(u64::from(u.tiles))),
                ];
                return cartridge_full(&at.0, Code::Rom32kOverflow.message_template(), &args);
            }
            (Rom0Size::AtLeast(n), _) => {
                let (place, owner) = section.as_ref().map_or_else(
                    || (at.0.clone(), String::new()),
                    |s| (format!("{}:{}", s.file, s.line), s.owner.clone()),
                );
                let args = [
                    ("section", owner),
                    ("bytes", thousands(u64::from(n))),
                    ("limit", limit),
                ];
                return cartridge_full(&place, Code::Rom32kOverflow.also_templates()[0], &args);
            }
            // Within the limit, or unmeasured: the backend's placement.
            _ => {}
        }
    }
    backend_refusal(path, section.as_ref(), size, measured.by_class, o)
}

/// Song `song`'s refusal, its data of `bytes` past one bank
/// ([`ldh_gb::hugedriver::oversized_song`]), `build_failed` (exit 4) as
/// every other song file's problem is (shot.rs ▸ asset_error), whatever
/// the cartridge: banking splits no section (review rv245 F5).
pub(crate) fn song_too_big(song: &str, bytes: u32) -> CliError {
    CliError::new(
        ErrorCode::BuildFailed,
        format!(
            "song {song}: its data takes {} bytes, past the {} one bank holds",
            thousands(u64::from(bytes)),
            thousands(u64::from(ldh_gb::ROM0_BYTES))
        ),
        format!(
            "shorten song {song}: fewer distinct patterns (each is 64 rows), or play a pattern again from the orders, until the song fits one 16 KB bank"
        ),
    )
}

/// D-ROM-32K-OVERFLOW at `place`, its message `template` filled with
/// `args`, as `build_failed` (exit 4).
fn cartridge_full(place: &str, template: &str, args: &[(&str, String)]) -> CliError {
    let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let fill = |t: &str| ldh_diag::fill(t, &args).unwrap_or_else(|_| t.to_owned());
    CliError::new(
        ErrorCode::BuildFailed,
        format!(
            "{place}: {}: {}",
            Code::Rom32kOverflow.name(),
            fill(template)
        ),
        fill(Code::Rom32kOverflow.remedy_template()),
    )
}

/// The backend's refusal of one section of `bytes` bigger than a 16 KB
/// bank, `unsupported` (exit 5), with the whole game's bytes by class
/// where the flat measuring build gave them.
fn bank_refusal(
    path: &str,
    section: Option<&ldh_gb::SectionSource>,
    bytes: u32,
    flat: &Measured,
) -> CliError {
    let at = section
        .map(|s| format!("{}:{}: in {}: ", s.file, s.line, s.owner))
        .unwrap_or_default();
    let game = match (flat.size, flat.by_class) {
        (Some((n, true)), Some(u)) => format!(
            "; the game's code and data take {} bytes (code {}, tables {}, tiles {})",
            thousands(u64::from(n)),
            thousands(u64::from(u.code)),
            thousands(u64::from(u.tables)),
            thousands(u64::from(u.tiles))
        ),
        _ => String::new(),
    };
    CliError::new(
        ErrorCode::Unsupported,
        format!(
            "{at}this section takes {} bytes, past the {} one bank holds{game}: a section must fit one bank, even banked",
            thousands(u64::from(bytes)),
            thousands(u64::from(ldh_gb::ROM0_BYTES))
        ),
        format!(
            "ldh run {path} runs it on the interpreter; a game whose sections each fit a bank builds"
        ),
    )
}

/// The backend's refusal, `unsupported` (exit 5): an MBC5 program the
/// banked layout cannot place either, a section bigger than one bank.
fn backend_refusal(
    path: &str,
    section: Option<&ldh_gb::SectionSource>,
    size: Rom0Size,
    by_class: Option<RomUse>,
    o: &Rom0Overflow,
) -> CliError {
    // One section too big is at its line; sections that together pass
    // ROM0 are the whole game's, wherever the linker gave up.
    let at = section
        .map(|s| format!("{}:{}: in {}: ", s.file, s.line, s.owner))
        .unwrap_or_default();
    let limit = thousands(u64::from(FIXED_BYTES));
    let classes = by_class.map_or_else(String::new, |u| {
        format!(
            " (code {}, tables {}, tiles {})",
            thousands(u64::from(u.code)),
            thousands(u64::from(u.tables)),
            thousands(u64::from(u.tiles))
        )
    });
    // Reached under MBC5 only when the banked layout's measuring build did
    // not link either (build_banks.rs): a section bigger than one bank.
    let tail = "the backend banks a game past ROM0 and bank 1, but each script, routine and table must fit one 16 KB bank";
    let bank = thousands(u64::from(ldh_gb::ROM0_BYTES));
    let message = match size {
        Rom0Size::Past(n) => format!(
            "{at}the game's code and data take {} bytes{classes}, and a section among them is bigger than one bank: {tail}",
            thousands(u64::from(n))
        ),
        Rom0Size::AtLeast(n) => format!(
            "{at}this code takes at least {} bytes, past the {bank} one bank holds: {tail}",
            thousands(u64::from(n))
        ),
        Rom0Size::PastBank(n) => format!(
            "{at}this section takes {} bytes, past the {bank} one bank holds: {tail}",
            thousands(u64::from(n))
        ),
        Rom0Size::Within(n) => format!(
            "{at}the game's code and data take {} bytes of the {limit} of ROM0 and bank 1{classes}, but the linker could place {} nowhere in its bank beside the sections there: {tail}",
            thousands(u64::from(n)),
            overflowing(o)
        ),
        Rom0Size::Unknown => format!(
            "{at}the linker could place {} nowhere in the {limit} bytes of ROM0 and bank 1 (the measuring build gave no size): {tail}",
            overflowing(o)
        ),
    };
    CliError::new(
        ErrorCode::Unsupported,
        message,
        format!(
            "ldh run {path} runs it on the interpreter; a game whose scripts, routines and tables each fit one bank builds"
        ),
    )
}

/// The section the overflow names, quoted for the refusal.
fn overflowing(o: &Rom0Overflow) -> String {
    match o {
        Rom0Overflow::Placement { section, .. }
        | Rom0Overflow::Section { section, .. }
        | Rom0Overflow::Bank { section, .. } => {
            format!("section `{section}`")
        }
    }
}
