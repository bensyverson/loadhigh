//! Leaf N9UfZG: what `ldh test --on rom` reads beside the record (ldh-interp
//! observe.rs, ldh test_rom_reads.rs): `played`, `shown`, `screen`, a RAM
//! map's cell, `lag` and `tear`. Each is shown to read the ROM, not the
//! interpreter: the interpreter runs the original program and the ROM is
//! built from a mutant that plays a tick late, writes its text's glyphs
//! the other way round and sets another tile, so each read diverges by
//! name; `lag` is judged on the ROM alone, and fails where the test wants
//! a lost frame the ROM did not lose.

use std::path::Path;

use ldh_interp::{Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport, run_tests_on};

use crate::rv102_probes::gbcli;

/// Where the build reads the game's art from: Sokoban's tiles beside it.
const ART_AT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/sokoban/g.ldh");

const GAME: &str = "game G { target: dmg, edition: 1 }
sfx boop
tiles cells (wall, floor, target)
map m cell 8 edits 4 legend {
  'w': wall, 'f': floor,
} \"\"\"
wwww
ffff
\"\"\"
var n: u8 = 0
scene S {
  map m
  every frame {
    n +%= 1
    if n == 2 { play boop }
    if n == 2 { settile(m, 3, 1, cells.target) }
  }
  text \"HI\" at (1, 1)
  loop { yield }
}
start S
test P \"boop plays in the second tick\" {
  tick 2
  expect played(boop)
}
test W \"HI shows\" {
  expect within 2: shown(\"HI\")
}
test C \"the screen\" {
  tick 3
  screen \"x.png\"
}
test M \"the cell set in the second tick\" {
  tick 2
  expect tile_at(m, 3, 1) == cells.target
}
test L \"a lost frame\" {
  tick 3
  expect lag == 1
}
test R \"no tear\" {
  tick 3
  expect tear == 0
}
";

/// The interpreter's run of `GAME` beside the ROM built from `mutant`.
fn beside_mutant(name: &str, mutant: &str) -> Option<Vec<TestReport>> {
    let bin = gbcli()?;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("test-on-rom-reads-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parse = |text: &str| vec![ldh_syntax::check("g.ldh", text)];
    let mparses = parse(mutant);
    let mchecked = ldh_check::check(&mparses);
    let mtyped = mchecked.runnable().expect("the mutant checks");
    let (lir, asm) =
        ldh::build::lower_and_emit(&bin, ART_AT, &mchecked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let mut companion =
        ldh::test_rom::RomCompanion::new("g.ldh", &bin, &work, &rom, &lir, mtyped).unwrap();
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

fn rom<'r>(reports: &'r [TestReport], name: &str) -> &'r RomOutcome {
    let r = reports.iter().find(|r| r.name == name).unwrap();
    r.rom.as_ref().unwrap()
}

fn diverged(r: &RomOutcome) -> (u32, &str, &str, &str) {
    match r {
        RomOutcome::Diverged {
            tick,
            path,
            interpreter,
            rom,
        } => (*tick, path, interpreter, rom),
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_read_beside_the_record_reads_the_rom() {
    let mutant = GAME
        .replace("if n == 2 {", "if n == 3 {")
        .replace("text \"HI\"", "text \"IH\"");
    let Some(reports) = beside_mutant("mutant", &mutant) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(
        diverged(rom(&reports, "P")),
        (2, "played(boop)", "true", "false")
    );
    let (_, path, interp, got) = diverged(rom(&reports, "W"));
    assert_eq!((path, interp, got), ("shown(\"HI\")", "true", "false"));
    let (tick, path, _, _) = diverged(rom(&reports, "C"));
    assert_eq!(tick, 3);
    assert!(path.starts_with("screen's map cell $98"), "{path}");
    assert_eq!(
        diverged(rom(&reports, "M")),
        (2, "m's cell (3, 1)", "kind 2", "kind 1")
    );
    match rom(&reports, "L") {
        RomOutcome::Failed { at, message } => {
            assert_eq!(at.text, "expect lag == 1");
            assert_eq!(message, "lag == 1 is false: lag is 0 on the ROM");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(rom(&reports, "R"), &RomOutcome::Agreed);
}

/// The original's own ROM agrees on every read; `lag == 1` still fails,
/// judged on the ROM alone.
#[test]
fn each_read_agrees_on_its_own_rom() {
    let Some(reports) = beside_mutant("same", GAME) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    for name in ["P", "W", "C", "M", "R"] {
        assert_eq!(rom(&reports, name), &RomOutcome::Agreed, "{name}");
    }
    assert!(matches!(rom(&reports, "L"), RomOutcome::Failed { .. }));
}
