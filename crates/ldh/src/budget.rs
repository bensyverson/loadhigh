//! `ldh budget [PATH] [--rom] [--wram] [--target T] [--passes LIST]
//! [--json] [--]` (07 ▸ Verbs, the Read row; 06 ▸ Budgets; leaf NL5BTy):
//! the game built as `ldh build` builds it, into a folder of its own, and
//! what the build's `.map` says it holds, by bank and class against the
//! cartridge layout, with its WRAM and HRAM, and the bank switches its
//! assembly makes. The figures are ldh-gb's ([`ldh_gb::map_use`],
//! [`ldh_gb::switch_sites`]); this module reads the flags, runs the build
//! and renders.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use ldh_gb::{ClassBytes, MapUse, RamUse, SwitchSite, WramSymbols};
use ldh_help::{ExitCode, Verb};
use ldh_ir::lir::RomLayout;
use ldh_target::Target;
use serde::Serialize;

use crate::args::UsageError;
use crate::budget_canvas::CanvasBudget;
use crate::budget_tiles::TileBudget;
use crate::check::FileRev;
use crate::error::CliError;
use crate::measure::thousands;
use crate::{Output, build, envelope, game};

/// `ldh budget`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BudgetArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    /// The ROM and its switches; with `wram` unset too, everything.
    pub rom: bool,
    /// The WRAM and HRAM.
    pub wram: bool,
    pub passes: ldh_opt::Passes,
    pub json: bool,
}

impl BudgetArgs {
    fn shows_rom(&self) -> bool {
        self.rom || !self.wram
    }

    fn shows_ram(&self) -> bool {
        self.wram || !self.rom
    }
}

pub fn parse(rest: &[String]) -> Result<BudgetArgs, UsageError> {
    let verb = Verb::Budget;
    let mut out = BudgetArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    let value = |args: &mut std::slice::Iter<'_, String>, flag: &str| {
        args.next()
            .cloned()
            .ok_or_else(|| UsageError::MissingValue {
                verb,
                flag: flag.to_owned(),
            })
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            _ if flags_end || !arg.starts_with('-') || arg == "-" => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            "--rom" => out.rom = true,
            "--wram" => out.wram = true,
            "--target" => {
                let given = value(&mut args, "--target")?;
                out.target = Some(
                    given
                        .parse()
                        .map_err(|_| UsageError::UnknownTarget { given })?,
                );
            }
            crate::args::PASSES => {
                out.passes = crate::args::passes(&value(&mut args, crate::args::PASSES)?)?;
            }
            flag if verb.flags_not_built().contains(&flag) => {
                return Err(UsageError::FlagNotBuilt {
                    verb,
                    flag: arg.clone(),
                });
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

/// The folder the budget's build goes in, removed when it ends.
struct Work(PathBuf);

impl Work {
    fn new() -> Work {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Work(std::env::temp_dir().join(format!("ldh-budget-{}-{nanos}", std::process::id())))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the budget found, before rendering.
struct Found {
    target: &'static str,
    layout: RomLayout,
    files: Vec<FileRev>,
    used: MapUse,
    /// The WRAM by LIR memory symbol (question 768 (b)).
    wram: WramSymbols,
    switches: Vec<SwitchSite>,
    stack: u32,
    /// The canvases' tiles by scene and save bytes, in a program with one.
    canvases: Option<CanvasBudget>,
    /// The background tiles each scene holds, in a program with a map.
    tiles: Option<TileBudget>,
}

pub fn budget_verb(a: &BudgetArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let files = crate::check::revs(&crate::sources::load(path)?);
    let g = game::load(path, a.target)?;
    let checked = game::check(path, &g)?;
    let work = Work::new();
    let rom = work.0.join("game.gb");
    let built = match build::build_rom(path, &g, &checked, &rom, &a.passes, None) {
        Ok(built) => built,
        // No ROM to measure, but the figures that say why are the WRAM
        // report: a `--rom` alone has nothing to show, so it still fails.
        Err(e) => match e.overrun.as_deref() {
            Some(o) if a.shows_ram() => {
                return Ok(crate::budget_overrun::report(
                    o,
                    &files,
                    (a.shows_rom(), a.json),
                    g.target.name(),
                ));
            }
            _ => match e.rom_overflow.as_deref() {
                Some(o) if a.shows_rom() => {
                    return Ok(crate::budget_overrun::rom_report(
                        o,
                        &files,
                        a.json,
                        g.target.name(),
                    ));
                }
                _ => return Err(e),
            },
        },
    };
    let map_file = rom.with_extension("map");
    let map = std::fs::read_to_string(&map_file).map_err(|e| build::io_error(&map_file, &e))?;
    let profile = g.target.profile();
    let used = ldh_gb::map_use(
        &map,
        u32::from(profile.wram.len()),
        u32::from(profile.hram.len()),
    )
    .ok_or_else(|| {
        CliError::new(
            ldh_help::ErrorCode::BuildFailed,
            format!("the build's map `{}` lists no ROM bank", map_file.display()),
            "a compiler defect: report it with the game that shows it",
        )
    })?;
    let found = Found {
        target: g.target.name(),
        layout: built.lir.cartridge.layout,
        files,
        switches: ldh_gb::switch_sites(&built.lir, &built.asm),
        wram: ldh_gb::wram_symbols(&built.lir),
        used,
        stack: u32::from(profile.stack_bytes),
        canvases: CanvasBudget::of(&built.lir),
        tiles: TileBudget::of(&checked.typed, &built.lir),
    };
    let exit = if found.used.over(found.stack) {
        ExitCode::No
    } else {
        ExitCode::Success
    };
    let text = if a.json {
        envelope::ok(&json(&found, a))
    } else {
        text(&found, a)
    };
    Ok(Output::stdout(text, exit))
}

/// How the layout is named: `rom:`'s spelling, or `mbc5`.
fn layout_name(l: RomLayout) -> &'static str {
    l.spelling().unwrap_or("mbc5")
}

/// `n` of `of` in tenths of a percent, rounded: `23.0%`.
fn percent(n: u32, of: u32) -> String {
    let tenths = (u64::from(n) * 1000 + u64::from(of) / 2) / u64::from(of.max(1));
    format!("{}.{}%", tenths / 10, tenths % 10)
}

fn n(v: u32) -> String {
    thousands(u64::from(v))
}

fn classes_text(c: &ClassBytes) -> String {
    format!(
        "code {}, tables {}, tiles {}, text {}, maps {}",
        n(c.code),
        n(c.tables),
        n(c.tiles),
        n(c.text),
        n(c.maps)
    )
}

/// The RAM sections a text report lists.
const TOP: usize = 5;

fn ram_text(out: &mut String, r: &RamUse) {
    for (name, bytes) in r.sections.iter().take(TOP) {
        out.push_str(&format!("  {}  {name}\n", n(*bytes)));
    }
}

/// The WRAM's largest memory symbols, then what the union and the
/// alignment hold of the total.
fn wram_text(out: &mut String, w: &WramSymbols) {
    for s in w.symbols.iter().take(TOP) {
        let place = if s.in_union {
            ", in the scene union"
        } else {
            ""
        };
        out.push_str(&format!("  {}  {}{place}\n", n(s.bytes), s.name));
    }
    let longest = w
        .longest
        .as_ref()
        .map(|s| format!(" scene {s}'s arm the longest,"))
        .unwrap_or_default();
    out.push_str(&format!(
        "  of them: {} in the scene union, its scenes overlaid,{longest} and {} of alignment\n",
        n(w.union),
        n(w.alignment)
    ));
}

fn text(f: &Found, a: &BudgetArgs) -> String {
    let mut out = String::new();
    if a.shows_rom() {
        let banks = ldh_gb::layout_banks(f.layout);
        out.push_str(&format!(
            "rom {}: {} of {} bytes, in {} of {banks} banks\n",
            layout_name(f.layout),
            n(f.used.rom_used()),
            n(banks * ldh_gb::BANK_BYTES),
            f.used.rom.len(),
        ));
        for b in &f.used.rom {
            out.push_str(&format!(
                "  bank {}  {} of {} ({}): {}\n",
                b.bank,
                n(b.used),
                n(b.capacity),
                percent(b.used, b.capacity),
                classes_text(&b.classes)
            ));
        }
        out.push_str(&format!("  all: {}\n", classes_text(&f.used.rom_classes())));
        switches_text(&mut out, f);
        if let Some(t) = &f.tiles {
            t.text(&mut out);
        }
    }
    if a.shows_ram() {
        let w = &f.used.wram;
        out.push_str(&format!(
            "wram {} of {} bytes ({}), and the stack's {} at the top\n",
            n(w.used),
            n(w.capacity),
            percent(w.used, w.capacity),
            n(f.stack)
        ));
        wram_text(&mut out, &f.wram);
        let h = &f.used.hram;
        out.push_str(&format!(
            "hram {} of {} bytes ({})\n",
            n(h.used),
            n(h.capacity),
            percent(h.used, h.capacity)
        ));
        ram_text(&mut out, h);
        if let Some(c) = &f.canvases {
            c.text(&mut out);
        }
    }
    for file in &f.files {
        out.push_str(&format!("rev {} {}\n", file.file, file.rev));
    }
    out
}

fn switches_text(out: &mut String, f: &Found) {
    if f.switches.is_empty() {
        out.push_str(if f.layout.has_mapper() {
            "switches: none; the game links in ROM0 and bank 1, which stay mapped\n"
        } else {
            "switches: none; rom: 32k has no mapper\n"
        });
        return;
    }
    out.push_str("switches, counted from the instructions, not measured:\n");
    for s in &f.switches {
        let sites = if s.sites == 1 {
            "1 site".to_owned()
        } else {
            format!("{} sites", s.sites)
        };
        let cost = s.switch.cost_m();
        let line = match &s.switch {
            ldh_gb::Switch::SceneStart { scene } => {
                format!("scene start {scene}: {sites}, {cost} M each")
            }
            ldh_gb::Switch::Trampoline { routine } => format!(
                "{}: call of {routine} through its trampoline: {sites}, {cost} M each over a direct call",
                s.section
            ),
            ldh_gb::Switch::FarRead { bytes } => format!(
                "{}: far read of {bytes} bytes: {sites}, {cost} M each ({} M over an unbanked read)",
                s.section,
                s.switch.over_m()
            ),
            ldh_gb::Switch::FarCopy { bytes } => format!(
                "{}: far copy of {bytes} bytes: {sites}, {cost} M each ({} M over an unbanked copy)",
                s.section,
                s.switch.over_m()
            ),
            ldh_gb::Switch::MapRead { routine } => format!(
                "{}: call of {routine}, switching the map's bank around its read: {sites}, {cost} M each over an unbanked read",
                s.section
            ),
            ldh_gb::Switch::MapInline => format!(
                "{}: map read switching the map's bank in place: {sites}, {cost} M each over an unbanked read",
                s.section
            ),
        };
        out.push_str(&format!("  {line}\n"));
    }
}

#[derive(Serialize)]
struct Classes {
    code: u32,
    tables: u32,
    tiles: u32,
    text: u32,
    maps: u32,
}

impl From<&ClassBytes> for Classes {
    fn from(c: &ClassBytes) -> Classes {
        Classes {
            code: c.code,
            tables: c.tables,
            tiles: c.tiles,
            text: c.text,
            maps: c.maps,
        }
    }
}

#[derive(Serialize)]
struct Bank {
    bank: u16,
    used: u32,
    capacity: u32,
    #[serde(flatten)]
    classes: Classes,
}

#[derive(Serialize)]
struct Rom {
    used: u32,
    capacity: u32,
    banks: Vec<Bank>,
    classes: Classes,
}

#[derive(Serialize)]
struct Section<'a> {
    section: &'a str,
    bytes: u32,
}

#[derive(Serialize)]
struct Ram<'a> {
    used: u32,
    capacity: u32,
    sections: Vec<Section<'a>>,
}

#[derive(Serialize)]
struct SymbolRow<'a> {
    symbol: &'a str,
    bytes: u32,
    union: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    slots: Option<u32>,
}

/// The WRAM: the map's figure, and its memory symbols with the union's
/// and the alignment's bytes, which sum to it.
#[derive(Serialize)]
struct Wram<'a> {
    used: u32,
    capacity: u32,
    stack: u32,
    symbols: Vec<SymbolRow<'a>>,
    union: u32,
    /// The scene of the union's longest arm (question 802 (c)).
    #[serde(skip_serializing_if = "Option::is_none")]
    union_longest: Option<&'a str>,
    alignment: u32,
}

#[derive(Serialize)]
struct SwitchRow<'a> {
    kind: &'static str,
    at: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<u16>,
    sites: u32,
    cost_m: u32,
    over_m: u32,
}

#[derive(Serialize)]
struct Budget<'a> {
    target: &'a str,
    layout: &'static str,
    files: &'a [FileRev],
    #[serde(skip_serializing_if = "Option::is_none")]
    rom: Option<Rom>,
    #[serde(skip_serializing_if = "Option::is_none")]
    switches: Option<Vec<SwitchRow<'a>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wram: Option<Wram<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hram: Option<Ram<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    canvases: Option<&'a CanvasBudget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tiles: Option<&'a TileBudget>,
    over: bool,
}

fn wram_json(f: &Found) -> Wram<'_> {
    Wram {
        used: f.used.wram.used,
        capacity: f.used.wram.capacity,
        stack: f.stack,
        symbols: f
            .wram
            .symbols
            .iter()
            .map(|s| SymbolRow {
                symbol: &s.name,
                bytes: s.bytes,
                union: s.in_union,
                slots: s.slots,
            })
            .collect(),
        union: f.wram.union,
        union_longest: f.wram.longest.as_deref(),
        alignment: f.wram.alignment,
    }
}

fn ram_json(r: &RamUse) -> Ram<'_> {
    Ram {
        used: r.used,
        capacity: r.capacity,
        sections: r
            .sections
            .iter()
            .map(|(section, bytes)| Section {
                section,
                bytes: *bytes,
            })
            .collect(),
    }
}

fn switch_json(s: &SwitchSite) -> SwitchRow<'_> {
    let (kind, target, bytes) = match &s.switch {
        ldh_gb::Switch::SceneStart { scene } => ("scene-start", Some(scene.as_str()), None),
        ldh_gb::Switch::Trampoline { routine } => ("trampoline", Some(routine.as_str()), None),
        ldh_gb::Switch::FarRead { bytes } => ("far-read", None, Some(u16::from(*bytes))),
        ldh_gb::Switch::FarCopy { bytes } => ("far-copy", None, Some(*bytes)),
        ldh_gb::Switch::MapRead { routine } => ("map-read", Some(routine.as_str()), None),
        ldh_gb::Switch::MapInline => ("map-inline", None, None),
    };
    SwitchRow {
        kind,
        at: &s.section,
        target,
        bytes,
        sites: s.sites,
        cost_m: s.switch.cost_m(),
        over_m: s.switch.over_m(),
    }
}

fn json<'a>(f: &'a Found, a: &BudgetArgs) -> Budget<'a> {
    let rom = a.shows_rom().then(|| Rom {
        used: f.used.rom_used(),
        capacity: ldh_gb::layout_banks(f.layout) * ldh_gb::BANK_BYTES,
        banks: f
            .used
            .rom
            .iter()
            .map(|b| Bank {
                bank: b.bank,
                used: b.used,
                capacity: b.capacity,
                classes: Classes::from(&b.classes),
            })
            .collect(),
        classes: Classes::from(&f.used.rom_classes()),
    });
    Budget {
        target: f.target,
        layout: layout_name(f.layout),
        files: &f.files,
        rom,
        switches: a
            .shows_rom()
            .then(|| f.switches.iter().map(switch_json).collect()),
        wram: a.shows_ram().then(|| wram_json(f)),
        hram: a.shows_ram().then(|| ram_json(&f.used.hram)),
        canvases: f.canvases.as_ref().filter(|_| a.shows_ram()),
        tiles: f.tiles.as_ref().filter(|_| a.shows_rom()),
        over: f.used.over(f.stack),
    }
}
