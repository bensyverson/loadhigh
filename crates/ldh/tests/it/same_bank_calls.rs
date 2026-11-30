//! Leaf SiXL77 (project/2026-11-27-typed-backend-design.md ▸ Step 4.1): in
//! the placed build, a call from a section the bank plan puts in its
//! callee's bank names the callee's entry, not its trampoline. ROM0 code,
//! a section in another bank and a stored address still go through the
//! trampoline, the measuring build keeps every routine behind one, and
//! the choice moves no byte: `call X` is three bytes for any `X`.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_gb::{BankPlan, BankSwitches, Banked, Place, Unit, banks_with};
use ldh_ir::lir::Program;

use crate::rv102_probes::gbcli;

/// Three procs called from a scene's script, one calling the other three,
/// and a kind's script calling it too.
const NEAR: &str = r"game Near { target: dmg, edition: 1 }
var x: u8 = 0
proc near(n: u8) { x +%= n }
proc away(n: u8) { x +%= n }
proc home(n: u8) { x +%= n }
proc mid(n: u8) {
  near(n)
  away(n)
  home(n)
}
proc other(n: u8) { near(n) }
actor K 8x8 {
  every frame { mid(1) }
}
scene One {
  spawn K()
  loop {
    mid(2)
    other(3)
    yield
  }
}
start One
";

/// NEAR lowered with no passes, so every proc stays a routine.
fn lowered() -> Program {
    let parses = vec![ldh_syntax::check("near.ldh", NEAR)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

fn routine(p: &Program, name: &str) -> usize {
    p.routines
        .iter()
        .position(|r| r.name == name)
        .unwrap_or_else(|| panic!("no routine {name}"))
}

fn script(p: &Program, name: &str) -> usize {
    p.scripts
        .iter()
        .position(|s| s.name == name)
        .unwrap_or_else(|| panic!("no script {name}"))
}

/// Routine `ri`'s entry label.
fn entry(p: &Program, ri: usize) -> String {
    format!("S{}_B{}", p.scripts.len() + ri, p.routines[ri].entry)
}

/// NEAR placed by hand: One's script, `mid` and `near` in bank 2; `away`
/// and `other` in bank 3; `home` and the kind's script in ROM0.
fn plan(p: &Program) -> BankPlan {
    let mut places = BTreeMap::new();
    places.insert(Unit::Script(script(p, "One.main")), Place::Bank(2));
    places.insert(Unit::Script(script(p, "K.every frame")), Place::Rom0);
    for (name, place) in [
        ("mid", Place::Bank(2)),
        ("near", Place::Bank(2)),
        ("away", Place::Bank(3)),
        ("other", Place::Bank(3)),
        ("home", Place::Rom0),
    ] {
        places.insert(Unit::Routine(routine(p, name)), place);
    }
    BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    }
}

/// The calls the section holding `unit` makes, in order.
fn calls_in(asm: &str, banked: &Banked, unit: Unit) -> Vec<String> {
    let name = &banked
        .units
        .iter()
        .find(|(_, u)| *u == unit)
        .unwrap_or_else(|| panic!("no section holds {unit:?}"))
        .0;
    let head = format!("SECTION \"{name}\"");
    let start = asm
        .find(&head)
        .unwrap_or_else(|| panic!("no section {name}"));
    let body = &asm[start + head.len()..];
    let end = body.find("\nSECTION ").unwrap_or(body.len());
    body[..end]
        .lines()
        .filter_map(|l| l.trim().strip_prefix("call "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_call_into_its_callers_own_bank_names_the_entry() {
    let p = lowered();
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let asm = ldh_gb::emit_banked(&p, &plan(&p)).unwrap();
    let [mid, near, away, home, other] =
        ["mid", "near", "away", "home", "other"].map(|n| routine(&p, n));
    // Bank 2 to bank 2, direct; bank 2 to bank 3, through the trampoline;
    // to ROM0, direct as before.
    assert_eq!(
        calls_in(&asm, &banked, Unit::Routine(mid)),
        [entry(&p, near), format!("Far{away}"), entry(&p, home)]
    );
    // The scene's script in bank 2: `mid` direct, `other` (bank 3) far.
    let main = calls_in(&asm, &banked, Unit::Script(script(&p, "One.main")));
    assert!(main.contains(&entry(&p, mid)), "{main:?}");
    assert!(main.contains(&format!("Far{other}")), "{main:?}");
    assert!(!main.contains(&format!("Far{mid}")), "{main:?}");
    // Bank 3 to bank 2: through the trampoline.
    assert_eq!(
        calls_in(&asm, &banked, Unit::Routine(other)),
        [format!("Far{near}")]
    );
    // ROM0 code calls every banked routine through its trampoline.
    let kind = calls_in(&asm, &banked, Unit::Script(script(&p, "K.every frame")));
    assert!(kind.contains(&format!("Far{mid}")), "{kind:?}");
    // Every banked routine keeps its trampoline, which ROM0 callers and
    // stored addresses still name and the plan counts.
    for ri in [mid, near, away, other] {
        assert!(asm.contains(&format!("\nFar{ri}:\n")), "Far{ri}");
    }
    assert!(!asm.contains(&format!("\nFar{home}:\n")));
    // The measuring build calls every routine through its trampoline, so
    // the plan's per-tick weights (plan_cost.rs) see every site.
    assert_eq!(
        calls_in(&banked.asm, &banked, Unit::Routine(mid)),
        [
            format!("Far{near}"),
            format!("Far{away}"),
            format!("Far{home}")
        ]
    );
}

/// Off, every call of a banked routine goes through its trampoline, as
/// before the switch; on and off, the placed assembly differs only in the
/// calls' targets, line for line: no byte moves, so the plan's measured
/// sizes hold.
#[test]
fn the_switch_changes_only_call_targets() {
    let p = lowered();
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let on = ldh_gb::emit_banked(&p, &plan(&p)).unwrap();
    let off = banks_with(BankSwitches::OFF, || {
        ldh_gb::emit_banked(&p, &plan(&p)).unwrap()
    });
    let [mid, near, away, home] = ["mid", "near", "away", "home"].map(|n| routine(&p, n));
    assert_eq!(
        calls_in(&off, &banked, Unit::Routine(mid)),
        [format!("Far{near}"), format!("Far{away}"), entry(&p, home)]
    );
    assert_ne!(on, off, "the switch changes some call");
    only_call_targets_differ(&on, &off);
}

fn only_call_targets_differ(on: &str, off: &str) {
    let (on, off): (Vec<&str>, Vec<&str>) = (on.lines().collect(), off.lines().collect());
    assert_eq!(on.len(), off.len());
    for (a, b) in on.iter().zip(&off) {
        if a != b {
            assert!(
                a.trim().starts_with("call ") && b.trim().starts_with("call Far"),
                "{a:?} against {b:?}"
            );
        }
    }
}

/// A real game's measuring build, plan and placed assembly, as `ldh
/// build` makes them (crates/ldh/src/build_banks.rs), in `work`, with
/// the sources its assembly includes; the measuring build's map is
/// `work/measure.map`.
pub(crate) fn placed(
    bin: &Path,
    at: &str,
    work: &Path,
) -> (Program, Banked, BankPlan, Vec<ldh_ir::lir::AsmSource>) {
    let loaded = ldh::game::load(at, None).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let checked = ldh::game::check(at, &loaded).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let lowered = ldh::build::lower_and_emit_from(bin, at, &checked, &ldh_opt::Passes::all(), None)
        .unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let banked = ldh_gb::emit_measuring(&lowered.lir).unwrap();
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).unwrap();
    let rom = work.join("measure.gb");
    ldh_gbcli::build_asm_with(bin, work, &banked.asm, &lowered.sources, &rom)
        .unwrap_or_else(|e| panic!("{at}: the measuring build: {e:?}"));
    let map = std::fs::read_to_string(rom.with_extension("map")).unwrap();
    let plan =
        ldh_gb::plan_banks(&lowered.lir, &banked, &map).unwrap_or_else(|e| panic!("{at}: {e:?}"));
    (lowered.lir, banked, plan, lowered.sources)
}

/// The music app's and the example games' placed assembly: no call goes
/// through a trampoline into the bank its section is placed in, some
/// call is direct for it, and switching it off moves no line.
#[test]
#[ignore = "pre-release: builds the music app and two banked games"]
fn prerelease_no_placed_call_goes_through_a_trampoline_into_its_own_bank() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("same_bank_calls");
    for (name, at) in [
        ("music", "../ldh-interp/tests/it/music_app"),
        ("rogue", "../../examples/rogue"),
        ("rpg", "../../examples/rpg"),
    ] {
        let (p, banked, plan, _) = placed(&bin, at, &tmp.join(name));
        let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
        let mut direct = 0;
        for (section, unit) in &banked.units {
            let Place::Bank(b) = plan.place(*unit) else {
                continue;
            };
            for target in calls_in(&asm, &banked, *unit) {
                if let Some(ri) = target.strip_prefix("Far").and_then(|r| r.parse().ok()) {
                    assert_ne!(
                        plan.place(Unit::Routine(ri)),
                        Place::Bank(b),
                        "{name}: {section} calls Far{ri} in its own bank {b}"
                    );
                } else if let Some(ri) = (0..p.routines.len()).find(|&ri| entry(&p, ri) == target) {
                    direct += u32::from(plan.place(Unit::Routine(ri)) == Place::Bank(b));
                }
            }
        }
        assert!(direct > 0, "{name}: no same-bank call to check");
        let off = banks_with(BankSwitches::OFF, || {
            ldh_gb::emit_banked(&p, &plan).unwrap()
        });
        only_call_targets_differ(&asm, &off);
    }
}
