//! `ldh build`'s banked build (06 ▸ Banking; patterns.md Errata 100): an
//! MBC5 game past ROM0 and bank 1 is emitted banked for a measuring build
//! ([`ldh_gb::emit_measuring`]), whose `.map` gives each section's size;
//! ldh-gb plans the banks from it ([`ldh_gb::plan_banks`]) and emits the
//! game again, placed ([`ldh_gb::emit_banked`]), which is built into the
//! ROM. A plan that cannot place the game is its D-ROM-OVERFLOW (08),
//! naming the bank and its largest contents; a measuring build that does
//! not link on a ROM section (one bigger than a bank) leaves the refusal to
//! build_rom0.rs, and on any other its error stands. The decisions are
//! ldh-gb's; this runs the builds.

use std::path::Path;

use gbcli_protocol::BuildMade;
use ldh_diag::Code;
use ldh_gbcli::BuildError;
use ldh_help::ErrorCode;
use ldh_ir::lir::{AsmSource, Program};

use crate::build_rom0::ManifestAt;
use crate::error::CliError;
use crate::measure::thousands;

/// What the banked build came to.
pub(crate) enum Banked {
    /// The final build's result: the ROM, or gbcli's refusal of it; and
    /// the placed assembly it was built from, which `ldh budget` reads.
    Built(Box<Result<BuildMade, BuildError>>, String),
    /// The plan could not place the game: D-ROM-OVERFLOW.
    Overflow(CliError),
    /// The measuring build did not link, or emitted nothing to measure:
    /// the unbanked refusal stands.
    Unmeasured,
}

/// The banked build of `lir` into `rom`, its builds in `work`, each with
/// `sources` beside its assembly (a song's, hUGEDriver's).
pub(crate) fn build(
    path: &str,
    lir: &Program,
    (gbcli, sources): (&Path, &[AsmSource]),
    work: &Path,
    rom: &Path,
    at: &ManifestAt,
) -> Result<Banked, CliError> {
    let banked = ldh_gb::emit_measuring(lir).map_err(|e| crate::build::emit_error(path, e))?;
    let measure = work.join("measure");
    let measured = measure.join("measure.gb");
    let made = ldh_gbcli::build_asm_with(gbcli, &measure, &banked.asm, sources, &measured);
    if made.is_err() {
        // A failure that is no ROM placement (HRAM past its 127 bytes,
        // patterns.md Errata 298) is the build's own, reported as gbcli
        // gave it, not as a section bigger than a bank.
        if crate::build_rom0::overflow(&made).is_none() {
            return Ok(Banked::Built(Box::new(made), banked.asm));
        }
        return Ok(Banked::Unmeasured);
    }
    let Ok(map) = std::fs::read_to_string(measured.with_extension("map")) else {
        return Ok(Banked::Unmeasured);
    };
    let plan = match ldh_gb::plan_banks(lir, &banked, &map) {
        Ok(plan) => plan,
        Err(o) => return Ok(Banked::Overflow(overflow(at, &o))),
    };
    let asm = ldh_gb::emit_banked(lir, &plan).map_err(|e| crate::build::emit_error(path, e))?;
    // The driver's code and the songs pinned where the plan put them.
    let sources = ldh_gb::hugedriver::placed_sources(lir, sources, &plan)
        .map_err(|e| crate::build::emit_error(path, e))?;
    let made = ldh_gbcli::build_asm_with(gbcli, &work.join("banked"), &asm, &sources, rom);
    // A link that finds no room in ROM0 for a game the plan admitted means
    // the plan's padding estimate fell short: D-ROM-OVERFLOW, not gbcli's
    // raw placement error. A bank 1 failure is the plan's own bank, not
    // that estimate, so it stays raw.
    if let Some(ldh_gb::Rom0Overflow::Placement {
        section,
        in_rom0: true,
    }) = crate::build_rom0::overflow(&made)
    {
        let planned = plan.used.first().copied().unwrap_or(0);
        return Ok(Banked::Overflow(link_overflow(&at.0, &section, planned)));
    }
    Ok(Banked::Built(Box::new(made), asm))
}

/// D-ROM-OVERFLOW at `at` for a banked link that placed `section` nowhere
/// in ROM0, which the plan had counted at `planned` bytes of its 16,384.
pub fn link_overflow(at: &str, section: &str, planned: u32) -> CliError {
    let owner = ldh_gb::section_source(&format!("\"{section}\"")).map_or_else(
        || section.to_owned(),
        |s| format!("{} ({}:{})", s.owner, s.file, s.line),
    );
    let message = format!(
        "bank 0 overflows: the linker found no room in ROM0 for {owner}, though the plan counted ROM0 at {} of {} bytes (the padding of aligned sections ran past its estimate)",
        thousands(u64::from(planned)),
        thousands(u64::from(ldh_gb::BANK_BYTES)),
    );
    CliError::new(
        ErrorCode::BuildFailed,
        format!("{at}: {}: {message}", Code::RomOverflow.name()),
        "shrink what ROM0 holds by a few hundred bytes (`ldh budget` prints its largest contents), or declare fewer aligned tables and maps".to_owned(),
    )
}

/// D-ROM-OVERFLOW at the manifest, `build_failed` (exit 4): its message
/// is 08's, filled; its remedy names what the plan cannot split.
fn overflow(at: &ManifestAt, o: &ldh_gb::RomOverflow) -> CliError {
    let mut contents: Vec<String> = o
        .contents
        .iter()
        .map(|(name, bytes)| format!("{name} ({})", thousands(u64::from(*bytes))))
        .collect();
    contents.push("…".to_owned());
    let args = [
        ("bank", o.bank.to_string()),
        ("over", thousands(u64::from(o.over))),
        ("contents", contents.join(", ")),
    ];
    let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let template = Code::RomOverflow.message_template();
    let message = ldh_diag::fill(template, &args).unwrap_or_else(|_| template.to_owned());
    // A map group's group is `bank NAME` or `map NAME` (bank_plan.rs).
    let remedy = if o.bank == 0 {
        "ROM0 holds the hardware layer, the actors' walks and the data the backend does not bank (map descriptors, text, sprite tiles): shrink the largest. The figure counts the padding of aligned sections and 256 bytes of headroom, so the linked size is smaller; `ldh budget` prints the figure and its largest contents".to_owned()
    } else if let Some(name) = o.group.strip_prefix("bank ") {
        format!(
            "the maps naming bank {name} share one 16 KB bank: name another bank for some of them"
        )
    } else if o.group.starts_with("map ") {
        format!("{} is bigger than one 16 KB bank: split it", o.group)
    } else {
        format!(
            "the scripts that run in {}, with its walk, share one bank: move code into procs that do not spawn, which the plan places apart (a proc that spawns is copied into every caller, so queue the spawns in a ring and spawn from one place; an on hit costs about 135 bytes for every pair of pool slots, so shrink the pools or test the overlap in one proc), or split the scene",
            o.group
        )
    };
    CliError::new(
        ErrorCode::BuildFailed,
        format!("{}: {}: {message}", at.0, Code::RomOverflow.name()),
        remedy,
    )
    .with_rom_overflow(o.clone())
}
