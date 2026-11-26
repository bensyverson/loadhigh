//! `ldh budget` of a game too big for WRAM (leaf tGcOM4): nothing is built,
//! so the report is the figures of the placement that did not fit
//! ([`ldh_lower::WramOverrun`]) instead of a ROM's and a map's.

use ldh_help::ExitCode;
use serde::Serialize;

use crate::check::FileRev;
use crate::measure::thousands;
use crate::{Output, envelope};

fn n(v: u32) -> String {
    thousands(u64::from(v))
}

/// The report of a game too big for WRAM: the region that did not fit,
/// each half's use and the largest symbols, with the verdict "no" as any
/// game over its budget has. Nothing was built, so there are no ROM
/// figures.
pub(crate) fn report(
    o: &ldh_lower::WramOverrun,
    files: &[FileRev],
    (shows_rom, json): (bool, bool),
    target: &str,
) -> Output {
    let text = if json {
        envelope::ok(&OverrunBudget {
            target,
            files,
            wram: WramOver {
                what: &o.what,
                region: &o.region,
                need: o.need,
                available: o.available,
                end: o.end,
                capacity: o.capacity,
                stack: o.stack,
                halves: o
                    .halves
                    .iter()
                    .map(|h| HalfRow {
                        name: h.name,
                        from: h.from,
                        size: h.size,
                        used: h.used,
                    })
                    .collect(),
                largest: o
                    .largest
                    .iter()
                    .map(|(symbol, bytes)| SymbolBytes {
                        symbol,
                        bytes: *bytes,
                    })
                    .collect(),
            },
            over: true,
        })
    } else {
        let mut out = format!("wram over: {}\n", o.what);
        out.push_str(&format!(
            "  the {} needs {} bytes in one piece after ${:04X}, kept on one side of $D000; {} are left there\n",
            o.region,
            n(o.need),
            o.end,
            n(o.available)
        ));
        out.push_str(&format!(
            "  {} bytes available ({} less the stack's {})\n",
            n(o.capacity),
            n(o.capacity + o.stack),
            n(o.stack)
        ));
        for h in &o.halves {
            out.push_str(&format!(
                "  {} ${:04X}  {} of {} bytes used\n",
                h.name,
                h.from,
                n(h.used),
                n(h.size)
            ));
        }
        out.push_str("  the largest placed before it:\n");
        for (name, bytes) in &o.largest {
            out.push_str(&format!("    {}  {name}\n", n(*bytes)));
        }
        if shows_rom {
            out.push_str("rom: not measured, the game was not built\n");
        }
        for file in files {
            out.push_str(&format!("rev {} {}\n", file.file, file.rev));
        }
        out
    };
    Output::stdout(text, ExitCode::No)
}

/// The report of a game the bank plan cannot place: the bank, what it
/// would hold against its 16,384 bytes, and its largest contents, with
/// the verdict "no". The figure is the plan's estimate, which counts the
/// padding of aligned sections and 256 bytes of headroom; nothing linked.
pub(crate) fn rom_report(
    o: &ldh_gb::RomOverflow,
    files: &[FileRev],
    json: bool,
    target: &str,
) -> Output {
    let held = ldh_gb::BANK_BYTES + o.over;
    let text = if json {
        envelope::ok(&RomOverBudget {
            target,
            files,
            rom_over: RomOver {
                bank: o.bank,
                held,
                limit: ldh_gb::BANK_BYTES,
                over: o.over,
                group: &o.group,
                contents: o
                    .contents
                    .iter()
                    .map(|(symbol, bytes)| SymbolBytes {
                        symbol,
                        bytes: *bytes,
                    })
                    .collect(),
            },
            over: true,
        })
    } else {
        let mut out = format!(
            "rom over: bank {} would hold {} of its {} bytes, {} over\n",
            o.bank,
            n(held),
            n(ldh_gb::BANK_BYTES),
            n(o.over)
        );
        out.push_str(
            "  the figure is the plan's estimate: it counts the padding of aligned sections and 256 bytes of headroom, so the linked size is smaller\n",
        );
        out.push_str(&format!(
            "  to move: {}\n  the largest contents:\n",
            o.group
        ));
        for (name, bytes) in &o.contents {
            out.push_str(&format!("    {}  {name}\n", n(*bytes)));
        }
        for file in files {
            out.push_str(&format!("rev {} {}\n", file.file, file.rev));
        }
        out
    };
    Output::stdout(text, ExitCode::No)
}

#[derive(Serialize)]
struct RomOver<'a> {
    bank: u16,
    held: u32,
    limit: u32,
    over: u32,
    group: &'a str,
    contents: Vec<SymbolBytes<'a>>,
}

#[derive(Serialize)]
struct RomOverBudget<'a> {
    target: &'a str,
    files: &'a [FileRev],
    rom_over: RomOver<'a>,
    over: bool,
}

#[derive(Serialize)]
struct HalfRow {
    name: &'static str,
    from: u32,
    size: u32,
    used: u32,
}

#[derive(Serialize)]
struct SymbolBytes<'a> {
    symbol: &'a str,
    bytes: u32,
}

/// The WRAM of a game that does not fit it.
#[derive(Serialize)]
struct WramOver<'a> {
    what: &'a str,
    region: &'a str,
    need: u32,
    available: u32,
    end: u32,
    capacity: u32,
    stack: u32,
    halves: Vec<HalfRow>,
    largest: Vec<SymbolBytes<'a>>,
}

#[derive(Serialize)]
struct OverrunBudget<'a> {
    target: &'a str,
    files: &'a [FileRev],
    wram: WramOver<'a>,
    over: bool,
}
