//! Leaf h22o4w: a test's `power_cycle` on the ROM (07 ▸ `ldh test`): gbcli
//! turns the machine off and on keeping the cartridge's battery RAM, as
//! the interpreter keeps its save memory, and the ROM's power-on state is
//! compared again before the test goes on. A ROM that loses its save (a
//! mutant that never saves) diverges from the interpreter after the cycle,
//! so a save that does not survive is never passed on the interpreter's
//! word.

use std::path::Path;

use ldh_interp::{Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport, run_tests_on};

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 1 saved
var plain: u8 = 1
var got: bool = false
scene A {
  got = restore(0)
  wait 2
  best = 7
  plain = 7
  save(0)
  loop { yield }
}
start A
test T \"the save survives a power cycle\" {
  tick 5
  expect best == 7 && plain == 7
  press a
  power_cycle
  tick 1
  expect got && best == 7 && plain == 1
  release a
  tick 1
}
";

/// The interpreter's run of `GAME` beside the ROM built from `source`.
fn beside(name: &str, source: &str) -> Option<Vec<TestReport>> {
    let bin = gbcli()?;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("test-on-rom-power-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parse = |text: &str| vec![ldh_syntax::check("g.ldh", text)];
    let rparses = parse(source);
    let rchecked = ldh_check::check(&rparses);
    let rtyped = rchecked.runnable().expect("the ROM's program checks");
    let (lir, asm) =
        ldh::build::lower_and_emit(&bin, "g.ldh", &rchecked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let mut companion =
        ldh::test_rom::RomCompanion::new("g.ldh", &bin, &work, &rom, &lir, rtyped).unwrap();
    let parses = parse(GAME);
    let checked = ldh_check::check(&parses);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests_on(
        &checked,
        &options,
        &mut || Control::Go,
        Some(&mut companion),
    )
    .unwrap();
    Some(run.reports)
}

#[test]
fn a_power_cycle_keeps_the_battery_on_both() {
    let Some(reports) = beside("same", GAME) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let r = &reports[0];
    assert_eq!(r.outcome, ldh_interp::TestOutcome::Passed);
    assert_eq!(r.rom, Some(RomOutcome::Agreed), "{r:?}");
}

/// The mutant never saves, so its power-on after the cycle restores
/// nothing: `got` is false on the ROM where the interpreter restored the
/// save, which the comparison names.
#[test]
fn a_rom_that_loses_its_save_diverges_after_the_power_cycle() {
    let mutant = GAME.replace("  save(0)\n", "");
    assert_ne!(mutant, GAME);
    let Some(reports) = beside("lost", &mutant) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let r = &reports[0];
    assert_eq!(r.outcome, ldh_interp::TestOutcome::Passed);
    match &r.rom {
        Some(RomOutcome::Diverged {
            path,
            interpreter,
            rom,
            ..
        }) => {
            assert_eq!(path, "vars.best", "{r:?}");
            assert_eq!((interpreter.as_str(), rom.as_str()), ("7", "1"));
        }
        other => panic!("{other:?}"),
    }
}
