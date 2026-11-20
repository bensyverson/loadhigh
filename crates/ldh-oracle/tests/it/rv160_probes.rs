//! Review rv160's probes of MBC5 banking (commit 7384dea1; 06 ▸ Banking;
//! patterns.md Errata 100 to 102). Each builds a game banked by a hand
//! plan, so the mechanism is exercised whatever the planner prefers, and
//! compares the ROM with the interpreter.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::Input;
use ldh_ir::lir::Program;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

fn lowered(name: &str, source: &str, optimize: bool) -> Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    if optimize {
        crate::built_roms::optimized(lir)
    } else {
        lir
    }
}

fn ticks(n: u32) -> Input {
    Input::from_json(&format!(r#"{{"ticks": {n}, "keys": [], "pokes": []}}"#)).unwrap()
}

/// The verdict's text where the ROM built from `lir` diverges from the
/// interpreter on `source` under `input`; None where it agrees.
fn diverges(
    bin: &Path,
    work: &Path,
    name: &str,
    source: &str,
    lir: &Program,
    rom: &Path,
    input: &Input,
) -> Option<String> {
    let layout = ldh_lower::layout_map(lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve =
        Serve::start(bin, work, Some((&format!("rv160-{name}"), rom))).expect("gbcli serve");
    let records = match run_rom(&mut serve, &plan, input) {
        Ok(r) => r,
        Err(e) => return Some(format!("the ROM did not run: {e:?}")),
    };
    let c = Case {
        name: name.into(),
        program: name.into(),
        input: input.clone(),
        layout,
        rom: String::new(),
    };
    let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    (!v.agrees()).then(|| format!("{v}"))
}

/// Every script in bank `script_bank`, every routine in `routine_bank`,
/// every table in `table_bank`, every scene's bank `script_bank`.
fn plan_all(p: &Program, script_bank: u16, routine_bank: u16, table_bank: u16) -> BankPlan {
    let mut places = BTreeMap::new();
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(script_bank));
    }
    for r in 0..p.routines.len() {
        places.insert(Unit::Routine(r), Place::Bank(routine_bank));
    }
    for t in 0..p.tables.len() {
        places.insert(Unit::Table(t), Place::Bank(table_bank));
    }
    BankPlan {
        scene_banks: vec![script_bank; p.scenes.len()],
        places,
        used: Vec::new(),
    }
}

/// F1: spawn points' code (points.asm's "points" section) is pinned to
/// `ROMX, BANK[1]`, which a banked game maps only while a scene in bank 1
/// is current; its tables moved to ROM0 (points.rs ▸ data) but the code
/// that reads them did not. A scene in bank 2 with spawn points then
/// calls PointsDespawn and PointsAdvance into whatever bank 2 holds at
/// those addresses. The same plan with the scene in bank 1 agrees.
#[test]
#[ignore = "rv160 red probe: points.asm stays in BANK[1] in a banked game"]
fn rv160_spawn_points_in_a_scene_banked_past_bank_1_agree() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = crate::spawns::WIDE.replace(
        "@ROWS@",
        &crate::spawns::rows(
            &[
                "..w..................ww.......r.........w.........r",
                "......................w",
            ],
            64,
            18,
        ),
    );
    let p = lowered("points", &src, false);
    let plan = plan_all(&p, 2, 3, 3);
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let pinned = asm.contains("ROMX, BANK[1]");
    let work = workdir("rv160", "points");
    let Some(rom) = build(&bin, &work, "points", &asm) else {
        return;
    };
    let v = diverges(&bin, &work, "points", &src, &p, &rom, &ticks(120));
    assert!(
        !pinned && v.is_none(),
        "pinned to bank 1: {pinned}; diverges:\n{}",
        v.unwrap_or_default()
    );
}

/// 01's Pong, its tones played by std.sound's effect player, a routine
/// SoundPublish reaches through its trampoline from the main loop, with
/// every routine in bank 3, every table in bank 4 and the scripts in bank
/// 2, under pong-rally's keys; the sound image is compared.
#[test]
#[ignore = "rv160 probe: green, kept as evidence"]
fn rv160_pongs_effect_player_in_a_third_bank_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = std::fs::read_to_string(crate::support::repo().join("spikes/s4/pong.ldh")).unwrap();
    let p = lowered("pong01", &src, true);
    let effects = p
        .sound
        .as_ref()
        .and_then(|s| s.effects)
        .expect("01's Pong has an effect player");
    let plan = plan_all(&p, 2, 3, 4);
    assert_eq!(plan.place(Unit::Routine(effects)), Place::Bank(3));
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("rv160", "pong01");
    let Some(rom) = build(&bin, &work, "pong01", &asm) else {
        return;
    };
    let mut input = crate::support::case("pong-rally").input;
    input.ticks = input.ticks.min(400);
    input.keys.retain(|k| k.tick < 400);
    if let Some(v) = diverges(&bin, &work, "pong01", &src, &p, &rom, &input) {
        panic!("diverges:\n{v}");
    }
}

/// Nested far calls: `outer` (bank 3) calls `inner` (bank 5) through its
/// trampoline, then reads `A` (bank 4) and calls `inner` again; the scene
/// (bank 2) reads `B` (bank 6) after each `outer`, and the kind's script,
/// in ROM0, reads `A` too. Each return must map the caller's bank again.
const NESTED: &str = r"game Nest { target: dmg, edition: 1 }
let A: u16[4] = [100, 200, 300, 400]
let B: u8[4] = [5, 6, 7, 8]
var i: u8 = 0
var s: u16 = 0
var b: u8 = 0
var k: u16 = 0
var m: u8 = 0
proc inner(n: u8) {
  m +%= n
}
proc outer(n: u8) {
  inner(n)
  s +%= A[(i + n) % 4]
  inner(n + 1)
}
actor T 8x8 {
  every frame { k = A[i % 4] }
}
scene One {
  spawn T()
  loop {
    outer(1)
    b = B[i % 4]
    i +%= 1
    yield
  }
}
start One
";

#[test]
#[ignore = "rv160 probe: green, kept as evidence"]
fn rv160_nested_far_calls_map_each_callers_bank_again() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("nest", NESTED, false);
    let r = |name: &str| {
        p.routines
            .iter()
            .position(|r| r.name == name)
            .unwrap_or_else(|| panic!("{name} is a routine"))
    };
    let mut plan = plan_all(&p, 2, 3, 4);
    plan.places
        .insert(Unit::Routine(r("inner")), Place::Bank(5));
    for (s, script) in p.scripts.iter().enumerate() {
        if matches!(script.owner, ldh_ir::lir::ScriptOwner::Kind(_)) {
            plan.places.insert(Unit::Script(s), Place::Rom0);
        }
    }
    let b = p.tables.iter().position(|t| t.len() == 4).expect("B");
    plan.places.insert(Unit::Table(b), Place::Bank(6));
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("rv160", "nest");
    let Some(rom) = build(&bin, &work, "nest", &asm) else {
        return;
    };
    if let Some(v) = diverges(&bin, &work, "nest", NESTED, &p, &rom, &ticks(30)) {
        panic!("diverges:\n{v}");
    }
}
