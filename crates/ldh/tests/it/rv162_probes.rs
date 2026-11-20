//! Review rv162's probes of `ldh test --on rom` (leaves CLMZta, N9UfZG):
//! the interpreter runs one source and the ROM is built from another (or
//! the same), as test_on_rom_reads.rs does.

use std::path::Path;

use ldh_interp::{Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport, run_tests_on};

use crate::rv102_probes::gbcli;

const ART_AT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spikes/s4/g.ldh");

/// The interpreter's run of `game`'s tests beside the ROM built from
/// `rom_src`.
fn beside(name: &str, game: &str, rom_src: &str) -> Option<Vec<TestReport>> {
    let bin = gbcli()?;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv162-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parse = |text: &str| vec![ldh_syntax::check("g.ldh", text)];
    let mparses = parse(rom_src);
    let mchecked = ldh_check::check(&mparses);
    let mtyped = mchecked.runnable().expect("the ROM's source checks");
    let (lir, asm) =
        ldh::build::lower_and_emit(ART_AT, &mchecked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let mut companion =
        ldh::test_rom::RomCompanion::new("g.ldh", &bin, &work, &rom, &lir, mtyped).unwrap();
    let parses = parse(game);
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the game checks");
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

fn rom<'r>(reports: &'r [TestReport], name: &str) -> &'r RomOutcome {
    let r = reports.iter().find(|r| r.name == name).unwrap();
    r.rom.as_ref().unwrap()
}

const STILL: &str = "game G { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  every frame { m +%= 1 }
  loop { yield }
}
start S
test Z \"n starts at 0, no tick\" {
  expect n == 0
}
test P \"n starts at 0, then is set\" {
  expect n == 0
  set n = 3
  tick 1
  expect n == 3
}
";

/// F1: the ROM's state at `$ready` (the interpreter's power-on record) is
/// never read or compared, so an `expect` before the first tick is judged
/// on the interpreter's power-on state alone. The ROM here powers on with
/// n = 7: test Z, which runs no tick, agrees; test P's poke writes n over
/// before the first comparison, so it agrees too.
#[test]
#[ignore = "rv162 red probe: F1, the ROM's power-on state is never compared, so an expect before the first tick passes on a ROM that disagrees"]
fn rv162_power_on_state_is_compared_before_the_first_tick() {
    let mutant = STILL.replace("var n: u8 = 0", "var n: u8 = 7");
    let Some(reports) = beside("power-on", STILL, &mutant) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (z, p) = (rom(&reports, "Z"), rom(&reports, "P"));
    assert!(
        matches!(z, RomOutcome::Diverged { .. }) && matches!(p, RomOutcome::Diverged { .. }),
        "Z: {z:?}; P: {p:?}"
    );
}

const ARRAY: &str = "game G { target: dmg, edition: 1 }
var a: u8[2] = [0, 0]
var n: u8 = 0
scene S {
  every frame { n = a[0] }
  loop { yield }
}
start S
test A \"a whole array written\" {
  set a = [5, 5]
  tick 1
  expect n == 5
}
";

/// F2: a test's write to a place the record does not carry (a whole
/// array, a reference) makes no change pokes_between sees, so it never
/// reaches the ROM and is not refused: here the ROM, its own build,
/// reports a divergence at `vars.n`, blaming the ROM for the harness's
/// dropped write, where 07 says such a write skips the test.
#[test]
#[ignore = "rv162 red probe: F2, a test's write to an untraced place (a whole array) is silently dropped on the ROM, not skipped"]
fn rv162_a_write_the_record_does_not_carry_skips_the_test() {
    let Some(reports) = beside("array", ARRAY, ARRAY) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert!(
        matches!(rom(&reports, "A"), RomOutcome::Skipped { .. }),
        "{:?}",
        rom(&reports, "A")
    );
}

const NO_TEXT: &str = "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  loop { yield }
}
start S
test L \"no frame lost\" {
  tick 6
  expect lag == 0
}
";

/// A program with no write queue has no `hTickOff`: `lag` on its own ROM.
#[test]
fn rv162_lag_on_a_rom_with_no_write_queue() {
    let Some(reports) = beside("no-text", NO_TEXT, NO_TEXT) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(rom(&reports, "L"), &RomOutcome::Agreed);
}
