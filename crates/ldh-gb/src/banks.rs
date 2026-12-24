//! MBC5 banking (06 ▸ Banking; patterns.md Errata 100 to 102): the
//! banked layout's types, its emission mode, the trampolines, and placing
//! each movable section where the plan (bank_plan.rs) put it.
//!
//! A game that links in ROM0 and bank 1 keeps that layout (Errata 44) and
//! switches no bank. One that does not is emitted again, banked: scripts,
//! routines, constant tables and maps' rows and cells are its movable
//! units, each a section of its own (a script's or routine's ends with
//! the descriptors of the text waits it steps, text_waits.rs ▸
//! body_data), and so is each scene's walk (patterns.md Errata 431);
//! everything else stays in ROM0 with the hardware layer, the actors'
//! walks and the trampolines. Each scene has a bank, switched in by its
//! scene start and kept mapped while it is current, holding the scripts
//! that run in it alone and its walk, which `TickScene` enters only
//! while the scene is current; scenes that share a script share a bank,
//! unless the script fits the ROM0 the routines leave, where it then
//! goes. hUGEDriver's code and every song's data, sources beside the
//! assembly, share one bank where they fit one, since the driver runs
//! only with a song's bank mapped; else the code stays in ROM0, which
//! the plan reads from the measuring build's `.map`.
//! The routines a tick calls most go to ROM0 while it has room
//! (bank_plan.rs) and are otherwise called through a ROM0 trampoline that
//! saves and restores the bank byte, except from a section the plan put
//! in the routine's own bank, which calls its entry; constant tables
//! first-fit into the bank of the scenes that read them, else any bank,
//! and are read through
//! `FarRead`, which switches the table's bank in around the read; every
//! map read switches the map's bank in by its handle (maps.asm ▸
//! MapBankIn; question 753 (a)). No
//! interrupt handler reads a movable unit, so none switches or restores a
//! bank (06 ▸ Interrupts ▸ Bank-switch protocol).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ldh_ir::lir::{Program, ScriptOwner};

use crate::asm::Asm;

/// The bank word and `FarRead`, embedded in a banked program.
pub(crate) const BANKS: &str = include_str!("banks.asm");

/// One switchable bank's bytes, and ROM0's.
pub const BANK_BYTES: u32 = 0x4000;

/// The most banks the plan uses: MBC5's low bank register addresses 256
/// (`$2000`), and the plan never writes its ninth bit (`$3000`).
pub const MAX_BANK: u16 = 255;

/// A trampoline's bytes (banks.asm's shape, emitted by lib.rs ▸
/// trampolines): `ldh a, [hCurBank]` 2, `push af` 1, `ld a, n` 2, `ldh
/// [hCurBank], a` 2, `ld [$2000], a` 3, `call` 3, `pop af` 1, `ldh
/// [hCurBank], a` 2, `ld [$2000], a` 3, `ret` 1.
pub const TRAMPOLINE_BYTES: u32 = 20;

/// ROM0 bytes the plan leaves free for rgblink's placement around the
/// fixed-address sections, beyond each aligned section's worst padding.
pub const ROM0_HEADROOM: u32 = 256;

/// The owner of the measuring build's trampolines section, which the plan
/// counts by [`TRAMPOLINE_BYTES`] instead.
pub(crate) const TRAMPOLINES: &str = "trampolines";

/// What a movable section holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Unit {
    /// Script `sid`'s blocks.
    Script(usize),
    /// Routine `ri`'s blocks.
    Routine(usize),
    /// Constant array `n`, `Table<n>`.
    Table(usize),
    /// Map `h`'s rows and cells, `MapRows<h>` and `MapCells<h>`; its
    /// descriptor and flag table stay in ROM0 (question 753 (a)).
    Map(usize),
    /// Parted sprite `i`'s store, `PartsStore_<i>`: its slot index and
    /// units, beside its descriptor and tables in the same section; the
    /// ROM0 index names the descriptor and this bank (patterns.md Errata
    /// 178, Revision 1962).
    PartsStore(usize),
    /// Tileset run `i`'s tiles, `TilesetTiles<i>`, which ProgramInit
    /// copies to video memory with the run's bank mapped, so any bank is
    /// right (tilesets.rs).
    Tiles(usize),
    /// Font run `i`'s tiles, `FontTiles<i>`, copied by ProgramInit with
    /// the run's bank mapped (fonts.rs), so any bank is right.
    FontTiles(usize),
    /// The blitted pictures' tiles, `PictureTiles`, which `PicturesInit`
    /// copies to video memory with the unit's bank mapped (pictures.rs),
    /// so any bank is right.
    PictureTiles,
    /// The sprite sheets' initial tiles, `SpriteTiles`, which `SpritesInit`
    /// copies to video memory with the unit's bank mapped (sprites.asm),
    /// so any bank is right.
    SpriteTiles,
    /// Scene `si`'s walk, `Tick_<si>` with its phases 3 and 4, which
    /// `TickScene` enters only while the scene is current and its bank
    /// mapped (patterns.md Errata 431).
    Walk(usize),
    /// hUGEDriver's code ([`crate::hugedriver::CODE_SECTION`]) and every
    /// song's data, sources beside the assembly, which share one bank
    /// when they fit one (patterns.md Errata 431).
    Music,
    /// The save routines ([`crate::saves::SAVES`]), which page SRAM, not
    /// ROM, so a bank of their own is right once the paging's ~120 bytes
    /// no longer fit ROM0 (question 771 (b)); their record, table and
    /// glyph table stay in ROM0, visible from the bank, and each entry
    /// point has a ROM0 trampoline (`saves.rs ▸ trampolines`).
    Saves,
}

/// Where a movable section goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Rom0,
    Bank(u16),
}

/// The banked layout: each scene's bank and each unit's place, and every
/// bank's bytes as the plan counts them (`ldh budget` reads the map's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankPlan {
    /// Scene `s`'s bank, mapped while it is the current scene.
    pub scene_banks: Vec<u16>,
    pub places: BTreeMap<Unit, Place>,
    /// The bytes each bank holds, index 0 ROM0's (its fixed sections, the
    /// trampolines and the units placed there, with the plan's reserve for
    /// alignment and headroom).
    pub used: Vec<u32>,
}

impl BankPlan {
    /// Where `u` goes; ROM0 for a unit the plan does not hold.
    pub fn place(&self, u: Unit) -> Place {
        self.places.get(&u).copied().unwrap_or(Place::Rom0)
    }

    /// Whether routine `ri` is called through its trampoline.
    pub fn far(&self, ri: usize) -> bool {
        matches!(self.place(Unit::Routine(ri)), Place::Bank(_))
    }
}

/// A banked game's assembly before placement: the text, every floating
/// section in ROMX so it links whatever its size, and which section holds
/// which unit.
#[derive(Clone, Debug)]
pub struct Banked {
    pub asm: String,
    pub units: Vec<(String, Unit)>,
}

/// D-ROM-OVERFLOW (08): bank `bank` (0 for ROM0) would hold `over` bytes
/// past its 16 KB; `contents` are its largest sections, largest first;
/// `group` names what to move (a scene, or the game's shared code).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RomOverflow {
    pub bank: u16,
    pub over: u32,
    pub contents: Vec<(String, u32)>,
    pub group: String,
}

/// Every ROM section's bytes an rgblink `.map` lists, by name.
pub fn section_sizes(map: &str) -> HashMap<String, u32> {
    rom_sections(map)
        .into_iter()
        .map(|(_, name, bytes, _)| (name, bytes))
        .collect()
}

/// The sections an rgblink `.map` lists in ROM0, with their bytes, in
/// its order.
pub(crate) fn rom0_sections(map: &str) -> Vec<(String, u32)> {
    rom_sections(map)
        .into_iter()
        .filter(|(rom0, ..)| *rom0)
        .map(|(_, name, bytes, _)| (name, bytes))
        .collect()
}

/// Where each section an rgblink `.map` lists in ROM0 starts, by name.
pub(crate) fn rom0_starts(map: &str) -> HashMap<String, u32> {
    rom_sections(map)
        .into_iter()
        .filter(|(rom0, ..)| *rom0)
        .map(|(_, name, _, start)| (name, start))
        .collect()
}

/// Every ROM section an rgblink `.map` lists, in its order: whether it is
/// in ROM0, its name, its bytes and its start address.
fn rom_sections(map: &str) -> Vec<(bool, String, u32, u32)> {
    let mut out = Vec::new();
    let mut bank = None;
    for line in map.lines() {
        let line = line.trim();
        if line.ends_with(':') && line.contains(" bank #") {
            bank = if line.starts_with("ROM0 ") {
                Some(true)
            } else if line.starts_with("ROMX ") {
                Some(false)
            } else {
                None
            };
            continue;
        }
        let (Some(rom0), Some(rest)) = (bank, line.strip_prefix("SECTION: ")) else {
            continue;
        };
        let bytes = rest
            .split_once("($")
            .and_then(|(_, r)| r.split_once(' '))
            .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok());
        let start = rest
            .strip_prefix('$')
            .and_then(|r| r.split_once('-'))
            .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok());
        if let (Some(bytes), Some(name)) = (bytes, rest.split('"').nth(1)) {
            out.push((rom0, name.to_owned(), bytes, start.unwrap_or(0)));
        }
    }
    out
}

/// The scenes each script can run in: its own scene's, or every scene
/// holding a group of its kind.
pub fn script_scenes(p: &Program) -> Vec<BTreeSet<usize>> {
    p.scripts
        .iter()
        .map(|s| match s.owner {
            ScriptOwner::Scene(si) => BTreeSet::from([si]),
            ScriptOwner::Kind(k) => (0..p.scenes.len())
                .filter(|&si| p.scenes[si].groups.iter().any(|&g| p.groups[g].kind == k))
                .collect(),
        })
        .collect()
}

/// `asm`'s sections holding `units` each in its planned place.
pub(crate) fn place(asm: &str, units: &[(String, Unit)], plan: &BankPlan) -> String {
    let kinds: HashMap<&str, String> = units
        .iter()
        .map(|(name, u)| {
            let kind = match plan.place(*u) {
                Place::Rom0 => "ROM0".to_owned(),
                Place::Bank(b) => format!("ROMX, BANK[{b}]"),
            };
            (name.as_str(), kind)
        })
        .collect();
    let mut out = String::with_capacity(asm.len());
    for line in asm.lines() {
        match line
            .strip_prefix("SECTION \"")
            .and_then(|r| r.split_once('"'))
            .and_then(|(name, _)| kinds.get(name).map(|k| (name, k)))
        {
            Some((name, kind)) => {
                out.push_str(&format!("SECTION \"{name}\", {kind}"));
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// How a program is emitted: unbanked (ROM0 and bank 1, switching
/// nothing), banked for the measuring build (every routine behind its
/// trampoline, every scene's bank a placeholder), or banked by a plan.
#[derive(Clone, Debug, Default)]
pub(crate) enum Mode {
    #[default]
    Off,
    Measure,
    Placed(BankPlan),
}

impl Mode {
    pub(crate) fn banked(&self) -> bool {
        !matches!(self, Mode::Off)
    }

    /// Whether a call of routine `ri` goes through its trampoline.
    pub(crate) fn far(&self, ri: usize) -> bool {
        match self {
            Mode::Off => false,
            Mode::Measure => true,
            Mode::Placed(plan) => plan.far(ri),
        }
    }

    /// Whether the save routines are called through a trampoline: never
    /// unbanked; always in the measuring build (their section is a ROMX
    /// placeholder there, so the map holds both it and the trampolines);
    /// in the placed build where the plan put `Unit::Saves` in a bank.
    pub(crate) fn saves_far(&self) -> bool {
        match self {
            Mode::Off => false,
            Mode::Measure => true,
            Mode::Placed(plan) => matches!(plan.place(Unit::Saves), Place::Bank(_)),
        }
    }

    /// Scene `si`'s bank; the measuring build's placeholder is bank 1,
    /// whose `ld a, n` has the same bytes.
    pub(crate) fn scene_bank(&self, si: usize) -> u16 {
        match self {
            Mode::Placed(plan) => plan.scene_banks.get(si).copied().unwrap_or(1),
            _ => 1,
        }
    }
}

/// Which of the banked build's call-site choices run, each measured on and
/// off (project/2026-11-27-typed-backend-design.md ▸ Step 4.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Switches {
    /// A call from a section the plan places in its callee's bank names
    /// the callee's entry, not its trampoline.
    pub same_bank: bool,
}

impl Switches {
    /// What the compiler runs.
    pub const DEFAULT: Switches = Switches { same_bank: true };
    /// Every choice off: every banked routine through its trampoline.
    pub const OFF: Switches = Switches { same_bank: false };
}

thread_local! {
    static SWITCHES: std::cell::Cell<Option<Switches>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the banked build's switches set to `sw` on this thread
/// (for tests and measurement).
pub fn with_switches<R>(sw: Switches, f: impl FnOnce() -> R) -> R {
    let before = SWITCHES.with(|s| s.replace(Some(sw)));
    let r = f();
    SWITCHES.with(|s| s.set(before));
    r
}

/// The label a call of routine `ri`, written now into `a`'s current
/// section, names: the routine's entry where the routine is in ROM0 or,
/// in the placed build, in the bank the plan places that section in
/// (code runs only with its own bank mapped); else its trampoline. The
/// same bytes either way, so the plan's measured sizes hold
/// (project/2026-11-27-typed-backend-design.md ▸ Step 4.1).
pub(crate) fn routine_target(a: &Asm, p: &Program, ri: usize) -> String {
    let near = match &a.bank {
        Mode::Placed(plan) if switches().same_bank => {
            let callee = plan.place(Unit::Routine(ri));
            matches!(callee, Place::Bank(_))
                && current_unit(a).is_some_and(|u| plan.place(u) == callee)
        }
        _ => false,
    };
    if near {
        entry(p, ri)
    } else {
        routine_address(a, p, ri)
    }
}

/// The label a stored address of routine `ri` names, which code anywhere
/// may call through: its trampoline wherever `a`'s mode calls it through
/// one, else its entry.
pub(crate) fn routine_address(a: &Asm, p: &Program, ri: usize) -> String {
    if a.bank.far(ri) {
        format!("Far{ri}")
    } else {
        entry(p, ri)
    }
}

fn entry(p: &Program, ri: usize) -> String {
    crate::label(p.scripts.len() + ri, p.routines[ri].entry)
}

/// The movable unit the section `a` is writing holds, if it holds one:
/// read from the last `SECTION` line, so text written past
/// [`Asm::unit_section`] (an embedded file's own sections) is no unit.
fn current_unit(a: &Asm) -> Option<Unit> {
    let at = a.text.rfind("\nSECTION \"")?;
    let name = a.text[at + "\nSECTION \"".len()..].split('"').next()?;
    a.units
        .iter()
        .rev()
        .find(|(n, _)| n == name)
        .map(|(_, u)| *u)
}

/// The switches in force: [`with_switches`]'s, else the default.
fn switches() -> Switches {
    SWITCHES.with(|s| s.get()).unwrap_or(Switches::DEFAULT)
}

/// Each banked routine's trampoline, `Far<ri>`, in ROM0 (patterns.md
/// Errata 100): the caller's bank saved on the stack, the routine's
/// switched in (`hCurBank` first, the register second), the routine
/// called, and the caller's bank restored the same way. Its bytes are
/// [`TRAMPOLINE_BYTES`].
pub(crate) fn trampolines(a: &mut Asm, p: &Program, file: &str) {
    let far: Vec<usize> = (0..p.routines.len()).filter(|&ri| a.bank.far(ri)).collect();
    if far.is_empty() {
        return;
    }
    a.section(file, 1, TRAMPOLINES, "ROM0");
    for ri in far {
        let entry = crate::label(p.scripts.len() + ri, p.routines[ri].entry);
        a.label(format!("Far{ri}"));
        a.op("ldh a, [hCurBank]");
        a.op("push af");
        a.op(format!("ld a, BANK({entry})"));
        a.op("ldh [hCurBank], a");
        a.op("ld [rROMB0], a");
        a.op(format!("call {entry}"));
        a.op("pop af");
        a.op("ldh [hCurBank], a");
        a.op("ld [rROMB0], a");
        a.op("ret");
    }
}
