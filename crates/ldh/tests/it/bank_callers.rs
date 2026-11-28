//! Leaf Q74h1X (project/2026-11-27-typed-backend-design.md ▸ Banks placed
//! by caller): a banked routine goes in the bank of its hottest callers,
//! so a size change in some other routine no longer moves it away from
//! them. Run on a hand-written `.map`, as `rom0_padding.rs` does, so each
//! routine's size is the test's to set.

use ldh_gb::{BANK_BYTES, BankPlan, Place, TRAMPOLINE_BYTES, Unit, plan_banks};
use ldh_ir::lir::Program;

/// Scene One's script calls `hot` twice and `filler` once; `hot` calls
/// `leaf`.
const SRC: &str = r"game Callers { target: dmg, edition: 1 }
var x: u8 = 0
proc leaf(n: u8) { x +%= n }
proc hot(n: u8) {
  leaf(n)
  x +%= n
}
proc filler(n: u8) { x +%= n }
scene One {
  loop {
    hot(1)
    hot(2)
    filler(3)
    yield
  }
}
start One
";

fn lowered() -> Program {
    let parses = vec![ldh_syntax::check("callers.ldh", SRC)];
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

/// The plan of SRC where scene One's script holds `scene` bytes and the
/// routines `hot`, `leaf` and `filler` the given bytes, ROM0 full so each
/// goes to a bank.
fn planned(scene: u32, hot: u32, leaf: u32, filler: u32) -> (Program, BankPlan) {
    let p = lowered();
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size_of = |unit: Unit| -> u32 {
        match unit {
            Unit::Script(_) => scene,
            Unit::Routine(r) => match p.routines[r].name.as_str() {
                "hot" => hot,
                "leaf" => leaf,
                "filler" => filler,
                other => panic!("routine {other}"),
            },
            _ => 0,
        }
    };
    // One fixed ROM0 section leaves the routines ten net bytes.
    let fixed = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION "))
        .filter_map(|l| l.split('"').nth(1))
        .find(|n| !banked.units.iter().any(|(u, _)| u == n) && !n.ends_with(":trampolines"))
        .expect("a fixed section")
        .to_owned();
    let routines = u32::try_from(p.routines.len()).unwrap();
    let fixed_bytes = BANK_BYTES - 256 - TRAMPOLINE_BYTES * routines - 10;
    let mut map = String::from("SUMMARY:\n\nROM0 bank #0:\n");
    map.push_str(&format!(
        "\tSECTION: $0000-${:04x} (${fixed_bytes:04x} bytes) [\"{fixed}\"]\n",
        fixed_bytes - 1
    ));
    map.push_str("\nROMX bank #1:\n");
    for (name, unit) in &banked.units {
        let bytes = size_of(*unit);
        if matches!(unit, Unit::Script(_) | Unit::Routine(_)) && bytes > 0 {
            map.push_str(&format!(
                "\tSECTION: $4000-${:04x} (${bytes:04x} bytes) [\"{name}\"]\n",
                0x4000 + bytes - 1
            ));
        }
    }
    let plan = plan_banks(&p, &banked, &map).unwrap_or_else(|e| panic!("{e:?}"));
    (p, plan)
}

fn bank(plan: &BankPlan, p: &Program, name: &str) -> u16 {
    match plan.place(Unit::Routine(routine(p, name))) {
        Place::Bank(b) => b,
        Place::Rom0 => panic!("{name} is in ROM0"),
    }
}

fn scene_bank(plan: &BankPlan) -> u16 {
    plan.scene_banks[0]
}

/// The script's bank is 5,000 bytes in; `hot` (9,000) fits beside it, and
/// whether `filler` also fits beside `hot` first, as 5,000 does and 7,000
/// does not, decides nothing about where `hot` goes.
#[test]
fn a_hot_routine_sits_beside_the_script_that_calls_it() {
    for filler in [5_000, 7_000] {
        let (p, plan) = planned(5_000, 9_000, 100, filler);
        assert_eq!(
            bank(&plan, &p, "hot"),
            scene_bank(&plan),
            "filler of {filler} bytes: {plan:?}"
        );
    }
}

/// `leaf` is called only by `hot`: it follows `hot` into the scene's bank
/// while there is room, whatever the filler's size.
#[test]
fn a_routine_follows_its_caller_routine() {
    for filler in [5_000, 7_000] {
        let (p, plan) = planned(5_000, 9_000, 2_000, filler);
        assert_eq!(bank(&plan, &p, "hot"), scene_bank(&plan));
        assert_eq!(
            bank(&plan, &p, "leaf"),
            bank(&plan, &p, "hot"),
            "filler of {filler} bytes: {plan:?}"
        );
    }
}

/// A routine that does not fit its caller's bank goes where it fits, and
/// no bank holds more than it can.
#[test]
fn a_routine_that_does_not_fit_its_callers_bank_goes_elsewhere() {
    let (p, plan) = planned(6_000, 9_000, 100, 9_000);
    assert_eq!(bank(&plan, &p, "hot"), scene_bank(&plan));
    assert_ne!(bank(&plan, &p, "filler"), scene_bank(&plan));
    assert!(plan.used.iter().all(|&b| b <= BANK_BYTES), "{plan:?}");
}
