//! Review rv162's probes of `ldh test --on rom` (leaves CLMZta, N9UfZG):
//! the interpreter runs one source and the ROM is built from another (or
//! the same), as test_on_rom_reads.rs does.

use std::path::Path;

use ldh_interp::{Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport, run_tests_on};

use crate::rv102_probes::gbcli;

const ART_AT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/sokoban/g.ldh");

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
        ldh::build::lower_and_emit(&bin, ART_AT, &mchecked, &ldh_opt::Passes::default()).unwrap();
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
fn rv162_power_on_state_is_compared_before_the_first_tick() {
    let mutant = STILL.replace("var n: u8 = 0", "var n: u8 = 7");
    let Some(reports) = beside("power-on", STILL, &mutant) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let want = RomOutcome::Diverged {
        tick: 0,
        path: "vars.n".into(),
        interpreter: "0".into(),
        rom: "7".into(),
    };
    assert_eq!(rom(&reports, "Z"), &want);
    assert_eq!(rom(&reports, "P"), &want);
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

const REFERENCE: &str = "game G { target: dmg, edition: 1 }
actor Hero 8x8 { }
var t: Hero? = none
var n: u8 = 0
scene S {
  spawn Hero(pos: (8, 8))
  every frame { n +%= 1 }
  loop { yield }
}
start S
test R \"a reference written\" {
  set t = none
  tick 1
  expect n == 1
}
";

/// F2: a test's write to a place the record does not carry (a reference)
/// makes no change pokes_between sees, so it never reaches the ROM and is
/// not refused: the ROM, its own build, reported a divergence, blaming
/// the ROM for the harness's dropped write, where 07 says such a write
/// skips the test. Since question 925 (a) the record carries an array's
/// elements where the layout places them (rulings ▸ Hundred-eighteenth
/// round 1), so the whole array written here, the probe's first example,
/// reaches the ROM as pokes and agrees (it was skipped); a reference is
/// still skipped.
#[test]
fn rv162_a_write_the_record_does_not_carry_skips_the_test() {
    let Some(reports) = beside("array", ARRAY, ARRAY) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(rom(&reports, "A"), &RomOutcome::Agreed);
    let Some(reports) = beside("reference", REFERENCE, REFERENCE) else {
        return;
    };
    assert!(
        matches!(rom(&reports, "R"), RomOutcome::Skipped { .. }),
        "{:?}",
        rom(&reports, "R")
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

/// A test the ROM side skips: it reads a ring, which the record does not
/// carry (it read an array's element, which the ROM side compares since
/// question 925 (a)).
const FAILS_SKIPPED: &str = "game G { target: dmg, edition: 1 }
var q: ring<u8, 4>
scene S {
  loop { yield }
}
start S
test F \"fails on the interpreter, skipped on the ROM\" {
  tick 1
  expect q.size() == 1
}
";

/// `ldh test` on `src` (written to a scratch folder `name`) with
/// `--on on`: its exit code and stdout.
fn ldh_test(bin: &Path, name: &str, src: &str, on: &str) -> (Option<i32>, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv162-cli-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("g.ldh"), src).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", on])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// F4: under `--on rom` the row is the ROM's status and the count line and
/// the exit follow the rows (07 ▸ `ldh test`: "Exit 1 when any row fails,
/// diverged or errs; a skipped test does not fail the run"), so a test the
/// interpreter fails but the ROM skips is a skipped row and exit 0; `--on
/// both` shows the worse, `fail`, and exits 1.
#[test]
fn rv162_on_rom_the_row_the_counts_and_the_exit_agree() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, text) = ldh_test(&bin, "fails-skipped-rom", FAILS_SKIPPED, "rom");
    assert!(
        text.starts_with("F skipped \"fails on the interpreter, skipped on the ROM\"\n"),
        "{text}"
    );
    assert!(
        text.ends_with(
            "1 test on rom: 0 pass, 0 fail, 0 diverged, 1 skipped, 0 rom-only, 0 error\n"
        ),
        "{text}"
    );
    assert_eq!(code, Some(0), "{text}");
    let (code, text) = ldh_test(&bin, "fails-skipped-both", FAILS_SKIPPED, "both");
    assert!(
        text.starts_with("F fail \"fails on the interpreter, skipped on the ROM\"\n"),
        "{text}"
    );
    assert_eq!(code, Some(1), "{text}");
}

const UNSHOWN: &str = "game G { target: dmg, edition: 1 }
tiles cells (wall, floor, target)
map m cell 8 ram legend {
  'w': wall, 'f': floor,
} \"\"\"
wwww
ffff
\"\"\"
var n: u8 = 0
scene A {
  map m
  loop { yield }
}
scene B {
  k: u8 = 0
  every frame { n +%= 1 }
  loop { yield }
}
start B
test T \"m's cell, read from a scene that does not show it\" {
  tick 1
  expect tile_at(m, 0, 1) == cells.floor
}
";

/// SUSPECTED (rv162): `tile_at` on a `ram` map the current scene does not
/// show reads its shadow, which is another scene's arm of the union: its
/// own build must agree, or be skipped by name, never diverge.
#[test]
fn rv162_tile_at_on_an_unshown_ram_map_does_not_diverge() {
    let Some(reports) = beside("unshown", UNSHOWN, UNSHOWN) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let r = rom(&reports, "T");
    assert!(
        matches!(r, RomOutcome::Agreed | RomOutcome::Skipped { .. }),
        "{r:?}"
    );
}
