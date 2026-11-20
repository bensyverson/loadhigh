//! Review rv164's fixes in `ldh budget` (leaf 2l8O6Q): a banked game's
//! scene-start stops are called through their trampoline (386a0dae), so
//! the budget's switches count that call where the scene start makes it.

use std::collections::BTreeMap;

use ldh_gb::{Place, Switch, Unit, switch_sites};

const QUIET: &str = r"game Quiet { target: dmg, edition: 1 }
use std.sound
var n: u8 = 0
scene A {
  voices pulse1, noise
  every frame {
    n +%= 1
    if n == 2 { sound.pulse(.one, sound.Tone(), sound.pitch(36)) }
    if n == 3 { goto B }
  }
  loop { yield }
}
scene B {
  voices wave
  every frame {
    n +%= 1
    if n == 7 { goto A }
  }
  loop { yield }
}
start A
";

/// QUIET lowered, its scripts and scene banks in bank 2 and every routine
/// in bank 3: the scene-start stops are a routine past ROM0.
fn banked() -> (ldh_ir::lir::Program, String, usize) {
    let parses = vec![ldh_syntax::check("quiet.ldh", QUIET)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("QUIET lowers");
    let voices = lir
        .sound
        .as_ref()
        .and_then(|s| s.voices)
        .expect("scenes own voices");
    let mut places = BTreeMap::new();
    for s in 0..lir.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    for r in 0..lir.routines.len() {
        places.insert(Unit::Routine(r), Place::Bank(3));
    }
    let plan = ldh_gb::BankPlan {
        scene_banks: vec![2; lir.scenes.len()],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&lir, &plan).expect("banked assembly");
    (lir, asm, voices)
}

#[test]
fn a_banked_scene_starts_stops_are_a_trampoline_switch() {
    let (lir, asm, voices) = banked();
    let name = &lir.routines[voices].name;
    let sites = switch_sites(&lir, &asm);
    let stops: Vec<_> = sites
        .iter()
        .filter(|s| matches!(&s.switch, Switch::Trampoline { routine } if routine == name))
        .collect();
    // Every scene start makes the call; the scene starts share one
    // section with the walks of their scene.
    let calls: u32 = stops.iter().map(|s| s.sites).sum();
    assert_eq!(calls, 2, "one call in each scene's start: {sites:#?}");
}
