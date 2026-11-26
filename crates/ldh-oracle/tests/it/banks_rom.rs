//! Leaf GjOO2A (06 ▸ Banking; patterns.md Errata 100 to 102): a banked
//! game's ROM agrees with the interpreter. One test places a small game
//! by hand, so each mechanism is exercised whatever the planner prefers:
//! each scene's bank switched in by its scene start, a routine in another
//! bank called through its trampoline (from both scenes), constant tables
//! in other banks read through `FarRead` (from scripts and from the
//! routine), and a kind's script shared by both scenes in ROM0. The other
//! builds a generated game of more than 64 KB of code and data through the
//! whole pipeline `ldh build` runs: the measuring build, the plan, the
//! banked build.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::Input;
use ldh_ir::lir::Program;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// `source` checked and lowered, with the optimization passes or not.
pub(crate) fn lowered(name: &str, source: &str, optimize: bool) -> Program {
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

/// The ROM built from `asm` agrees with the interpreter on `source` for
/// `ticks` ticks.
pub(crate) fn agrees(
    bin: &Path,
    work: &Path,
    name: &str,
    source: &str,
    lir: &Program,
    rom: &Path,
    ticks: u32,
) {
    let layout = ldh_lower::layout_map(lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input =
        Input::from_json(&format!(r#"{{"ticks": {ticks}, "keys": [], "pokes": []}}"#)).unwrap();
    let mut serve =
        Serve::start(bin, work, Some((&format!("banks-{name}"), rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    assert!(v.agrees(), "{name} diverges:\n{v}");
}

/// The ROM's bytes, and the bank a symbol of its `.sym` is in.
fn bank_of(rom: &Path, label: &str) -> Option<u16> {
    let sym = std::fs::read_to_string(rom.with_extension("sym")).ok()?;
    sym.lines().find_map(|l| {
        let (at, name) = l.split_once(' ')?;
        (name.trim() == label).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

const HAND: &str = r"game Hand { target: dmg, edition: 1 }
let A: u16[8] = [11, 22, 33, 44, 55, 66, 77, 88]
let B: u8[4] = [9, 8, 7, 6]
var i: u8 = 0
var got: u16 = 0
var low: u8 = 0
var calls: u8 = 0
var beats: u8 = 0
proc bump(n: u8) {
  calls += n
  low = B[calls % 4]
}
actor T 8x8 {
  every frame { beats += 1 }
}
scene One {
  spawn T()
  loop {
    got = A[i % 8]
    bump(1)
    i += 1
    if i == 6 { goto Two }
    yield
  }
}
scene Two {
  spawn T()
  loop {
    got = A[(i + 3) % 8]
    bump(2)
    i += 1
    if i == 13 {
      i = 0
      goto One
    }
    yield
  }
}
start One
";

/// A plan by hand: scene One in bank 2, Two in bank 5, `bump` in bank 3,
/// `A` in bank 4, `B` in bank 6, and kind T's script, which both scenes
/// run, in ROM0.
fn hand_plan(p: &Program) -> BankPlan {
    let mut places = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        let place = match script.owner {
            ldh_ir::lir::ScriptOwner::Scene(0) => Place::Bank(2),
            ldh_ir::lir::ScriptOwner::Scene(_) => Place::Bank(5),
            ldh_ir::lir::ScriptOwner::Kind(_) => Place::Rom0,
        };
        places.insert(Unit::Script(s), place);
    }
    let bump = p
        .routines
        .iter()
        .position(|r| r.name == "bump")
        .expect("bump stays a routine with no passes");
    places.insert(Unit::Routine(bump), Place::Bank(3));
    assert_eq!(p.tables.len(), 2, "A and B");
    let a = p.tables.iter().position(|t| t.len() == 16).unwrap();
    places.insert(Unit::Table(a), Place::Bank(4));
    places.insert(Unit::Table(1 - a), Place::Bank(6));
    BankPlan {
        scene_banks: vec![2, 5],
        places,
        used: Vec::new(),
    }
}

#[test]
fn a_game_placed_in_six_banks_by_hand_agrees_with_the_interpreter() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("hand", HAND, false);
    let plan = hand_plan(&p);
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("banks", "hand");
    let Some(rom) = build(&bin, &work, "hand", &asm) else {
        return;
    };
    // Each unit landed where the plan put it.
    assert_eq!(
        bank_of(&rom, "Table0")
            .zip(bank_of(&rom, "Table1"))
            .map(|(x, y)| x.max(y)),
        Some(6)
    );
    assert_eq!(bank_of(&rom, "FarRead"), Some(0));
    assert_eq!(bank_of(&rom, "Far0"), Some(0));
    agrees(&bin, &work, "hand", HAND, &p, &rom, 40);
}

/// A game of `scenes` scenes, each with `tables` constant tables of 256
/// `u32`s that only it reads, every one read each tick, and a kind every
/// scene holds; each scene goes to the next after three ticks.
pub fn big_game(scenes: usize, tables: usize) -> String {
    let mut s = String::from("game Big { target: dmg, edition: 1 }\n");
    for n in 0..scenes {
        for j in 0..tables {
            let id = (n * tables + j) as u64;
            let values: Vec<String> = (0..256u64)
                .map(|k| ((id * 2_654_435 + k * 40_503 + 17) % 2_000_000_000).to_string())
                .collect();
            s.push_str(&format!(
                "let T{n}_{j}: u32[256] = [{}]\n",
                values.join(", ")
            ));
        }
    }
    s.push_str("var i: u8 = 0\nvar t: u8 = 0\nvar beats: u8 = 0\n");
    for j in 0..tables {
        s.push_str(&format!("var g{j}: u32 = 0\n"));
    }
    s.push_str("actor Tick 8x8 {\n  every frame { beats +%= 1 }\n}\n");
    for n in 0..scenes {
        s.push_str(&format!(
            "scene S{n} {{\n  spawn Tick()\n  t = 0\n  loop {{\n"
        ));
        for j in 0..tables {
            s.push_str(&format!("    g{j} = T{n}_{j}[i]\n"));
        }
        s.push_str(&format!(
            "    i +%= 37\n    t += 1\n    if t == 3 {{ goto S{} }}\n    yield\n  }}\n}}\n",
            (n + 1) % scenes
        ));
    }
    s.push_str("start S0\n");
    s
}

/// `ldh build`'s banked pipeline (crates/ldh/src/build_banks.rs) on `lir`:
/// the measuring build, the plan from its `.map`, the banked build. None
/// when gbcli has no RGBDS.
pub fn build_banked(
    bin: &Path,
    work: &Path,
    name: &str,
    lir: &Program,
) -> Option<(PathBuf, BankPlan)> {
    let banked = ldh_gb::emit_measuring(lir).expect("measuring assembly");
    let measure = work.join("measure");
    std::fs::create_dir_all(measure.join(".gbcli")).unwrap();
    build(bin, &measure, name, &banked.asm)?;
    let map =
        std::fs::read_to_string(measure.join(format!("{name}.map"))).expect("the measuring .map");
    let plan = ldh_gb::plan_banks(lir, &banked, &map).expect("a plan");
    let asm = ldh_gb::emit_banked(lir, &plan).expect("banked assembly");
    let rom = build(bin, work, name, &asm)?;
    Some((rom, plan))
}

/// Criterion APY: more than 64 KB of code and data, built banked, agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_game_past_64_kb_builds_banked_and_agrees_with_the_interpreter() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let source = big_game(9, 8);
    let lir = lowered("big", &source, true);
    let work = workdir("banks", "big");
    let Some((rom, plan)) = build_banked(&bin, &work, "big", &lir) else {
        return;
    };
    let bytes = std::fs::metadata(&rom).unwrap().len();
    assert!(bytes > 64 * 1024, "{bytes} bytes");
    let used: u32 = plan.used.iter().sum();
    assert!(used > 64 * 1024, "{used} bytes of code and data: {plan:?}");
    // Each scene's script and tables share its bank, and no two scenes
    // share one (each working set is past half a bank).
    for (s, script) in lir.scripts.iter().enumerate() {
        let ldh_ir::lir::ScriptOwner::Scene(si) = script.owner else {
            continue;
        };
        let home = Place::Bank(plan.scene_banks[si]);
        assert_eq!(plan.place(Unit::Script(s)), home);
        for op in script.blocks.iter().flat_map(|b| &b.ops) {
            if let ldh_ir::lir::Op::LoadAt {
                array: ldh_ir::lir::ArrayAt::Rom(n),
                ..
            } = op
            {
                assert_eq!(plan.place(Unit::Table(*n)), home, "Table{n}");
            }
        }
    }
    let banks: std::collections::BTreeSet<u16> = plan.scene_banks.iter().copied().collect();
    assert_eq!(banks.len(), 9, "{plan:?}");
    // Each scene's walk is in its scene's bank (Errata 431), so every
    // tick below enters a walk in a switchable bank.
    for (si, &b) in plan.scene_banks.iter().enumerate() {
        assert_eq!(plan.place(Unit::Walk(si)), Place::Bank(b), "{plan:?}");
        assert_eq!(bank_of(&rom, &format!("Tick_{si}")), Some(b), "Tick_{si}");
    }
    agrees(&bin, &work, "big", &source, &lir, &rom, 60);
}
