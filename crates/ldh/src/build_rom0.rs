//! `ldh build`'s refusal of a program whose code and data pass ROM0 and
//! bank 1, the banks the backend places in until it switches banks (06 ▸
//! Banking; leaf `U88aro`; patterns.md Errata 44): RGBDS's refusal read by
//! ldh-gb ([`ldh_gb::rom0_overflow`]),
//! the size measured by a second build with the sections in ROMX
//! ([`ldh_gb::measuring_asm`], [`ldh_gb::rom_bytes_used`]), and the error,
//! `unsupported` (exit 5), naming the size and the limit, and the `.ldh`
//! line of a section too big by itself. The measuring build runs only after a
//! build failed so.

use std::path::Path;

use ldh_gb::{FIXED_BYTES, Rom0Overflow, Rom0Size};
use ldh_gbcli::{BuildError, HarnessError};
use ldh_help::ErrorCode;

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

/// The bytes `asm` takes, measured by building it with its sections in
/// ROMX in `work`, or at least the bytes of a section RGBDS stopped; None
/// when the measuring build fails otherwise.
fn measure(gbcli: &Path, work: &Path, asm: &str) -> Option<(u32, bool)> {
    let rom = work.join("measure.gb");
    let made = ldh_gbcli::build_asm(gbcli, work, &ldh_gb::measuring_asm(asm), &rom);
    match made {
        Ok(_) => {
            let map = std::fs::read_to_string(rom.with_extension("map")).ok()?;
            ldh_gb::rom_bytes_used(&map).map(|n| (n, true))
        }
        Err(_) => match overflow(&made)? {
            Rom0Overflow::Section { bytes, .. } => Some((bytes, false)),
            Rom0Overflow::Placement { .. } => None,
        },
    }
}

/// The refusal of the game at `path`, whose assembly `asm` overflowed ROM0
/// as `o` says; the measuring build, if one is needed, runs in `work`.
pub(crate) fn refusal(
    path: &str,
    gbcli: &Path,
    work: &Path,
    asm: &str,
    o: &Rom0Overflow,
) -> CliError {
    // One section too big is at its line; sections that together pass
    // ROM0 are the whole game's, wherever the linker gave up.
    let at = match o {
        Rom0Overflow::Section { section, .. } => ldh_gb::section_source(&format!("\"{section}\""))
            .map(|s| format!("{}:{}: in {}: ", s.file, s.line, s.owner))
            .unwrap_or_default(),
        Rom0Overflow::Placement { .. } => String::new(),
    };
    let size = match o {
        Rom0Overflow::Section { bytes, .. } => Some((*bytes, false)),
        Rom0Overflow::Placement { .. } => measure(gbcli, work, asm),
    };
    let limit = thousands(u64::from(FIXED_BYTES));
    let tail = "the backend places scripts in bank 1 and the rest in ROM0 until it switches banks";
    let message = match ldh_gb::rom0_size(size) {
        Rom0Size::Past(n) => format!(
            "{at}the game's code and data take {} bytes, past the {limit} of ROM0 and bank 1: {tail}",
            thousands(u64::from(n))
        ),
        Rom0Size::AtLeast(n) => format!(
            "{at}this code takes at least {} bytes, past the {limit} of ROM0 and bank 1: {tail}",
            thousands(u64::from(n))
        ),
        Rom0Size::Within(n) => format!(
            "{at}the game's code and data take {} bytes of the {limit} of ROM0 and bank 1, but the linker could place {} nowhere in its bank beside the sections there: {tail}",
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
            "ldh run {path} runs it on the interpreter; a game whose scripts fit bank 1 builds"
        ),
    )
}

/// The section the overflow names, quoted for the refusal.
fn overflowing(o: &Rom0Overflow) -> String {
    match o {
        Rom0Overflow::Placement { section } | Rom0Overflow::Section { section, .. } => {
            format!("section `{section}`")
        }
    }
}
