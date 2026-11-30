//! Leaf CLMZta: `ldh test --on rom` and `--on both` (07 ▸ `ldh test`).
//! The reference games' tests run on the ROM `ldh build` makes beside the
//! interpreter, every test either passing on both or reported skipped on
//! the ROM by name, never passed silently; a ROM that differs from the
//! interpreter (a mutant, built from another source) is reported as a
//! divergence with its tick and field. The builds need gbcli: without
//! one they say so and pass.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh::args_interp::On;
use ldh_interp::{Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests_on};

use crate::rv102_probes::gbcli;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The guard a pre-release run passes: gbcli's wall guard is host time, not
/// the game's work, and a sweep that takes seconds on an idle machine has
/// tripped the default 60 s on a loaded one (leaf AWPVOP). gbcli's own
/// remedy is to raise it, up to an hour.
const PRERELEASE_WALL_GUARD: u32 = 3600;

fn ldh_test(
    bin: &Path,
    game: &str,
    on: &str,
    wall_guard: Option<u32>,
) -> (Output, serde_json::Value) {
    let mut args = vec![
        "test".to_owned(),
        game.to_owned(),
        "--on".to_owned(),
        on.to_owned(),
    ];
    if let Some(g) = wall_guard {
        args.extend(["--wall-guard".to_owned(), g.to_string()]);
    }
    args.extend(["--json".to_owned()]);
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(&args)
        .current_dir(repo())
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim())
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    (out, v)
}

/// `ldh test GAME --on both` exits 0, and each test's ROM status is the
/// one given: `pass`, or `skipped` with the form named. The JSON, or None
/// with no gbcli.
fn passes_on_both(
    game: &str,
    want: &[(&str, &str, &str)],
    wall_guard: Option<u32>,
) -> Option<serde_json::Value> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let (out, v) = ldh_test(&bin, game, "both", wall_guard);
    assert_eq!(out.status.code(), Some(0), "{v}");
    let r = &v["result"];
    assert_eq!(r["on"], "both", "{v}");
    let tests = r["tests"].as_array().unwrap();
    assert_eq!(tests.len(), want.len(), "{v}");
    for (t, (name, status, why)) in tests.iter().zip(want) {
        assert_eq!(t["name"], *name, "{t}");
        assert_eq!(t["rom"]["status"], *status, "{t}");
        let msg = t["rom"]["message"].as_str().unwrap_or("");
        assert!(msg.contains(why), "{name}: {msg}");
    }
    assert_eq!(
        (
            r["fail"].as_u64(),
            r["diverged"].as_u64(),
            r["error"].as_u64()
        ),
        (Some(0), Some(0), Some(0)),
        "{v}"
    );
    Some(v)
}

#[test]
fn the_frozen_pong_has_no_tests_and_builds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, v) = ldh_test(&bin, "fixtures/programs/pong.ldh", "both", None);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(
        v["result"]["tests"].as_array().map(Vec::len),
        Some(0),
        "{v}"
    );
}

#[test]
fn the_platformer_passes_on_both() {
    passes_on_both(
        "examples/platformer/platformer.ldh",
        &[
            ("F1", "pass", ""),
            ("F2", "pass", ""),
            ("F3", "pass", ""),
            ("F4", "pass", ""),
            ("F5", "pass", ""),
            ("F6", "pass", ""),
            ("F7", "pass", ""),
            ("F8", "pass", ""),
        ],
        None,
    );
}

/// 01's Pong with its tests (leaf N9UfZG): P2 to P7 start `in Play`,
/// which the title powers on before, so they run on a ROM built to power
/// on in Play; P1 reads `shown`, P4 `played`.
#[test]
fn pong_with_tests_passes_on_both() {
    passes_on_both(
        "examples/pong/pong.ldh",
        &[
            ("P1", "pass", ""),
            ("P2", "pass", ""),
            ("P3", "pass", ""),
            ("P4", "pass", ""),
            ("P5", "pass", ""),
            ("P6", "pass", ""),
            ("P7", "pass", ""),
        ],
        None,
    );
}

#[test]
fn sokoban_passes_on_both() {
    passes_on_both(
        "examples/sokoban/sokoban.ldh",
        &[
            ("S1", "pass", ""),
            ("S2", "pass", ""),
            ("S3", "pass", ""),
            ("S4", "pass", ""),
            ("S5", "pass", ""),
            ("S6", "pass", ""),
        ],
        None,
    );
}

/// The fifth reference game (leaf y0nCst): the English and Japanese
/// adventure, its boxes in Misaki's variable font and its menus in a fixed
/// one, every text picked by the language. The story tests A1 to A5 pass
/// on both executors; A6, A7 and A8 replay A2's, A3's and A5's keys to
/// compare the screen (its map cells, and the pixels of the box's owned
/// tiles: ldh-interp harness.rs ▸ `Observation::Screen`), which only the
/// ROM run judges, so the interpreter reports them rom-only. Until leaf
/// `ZDgMee` the screens sat inside A2, A3 and A5, which made those
/// rom-only on the interpreter.
#[test]
fn the_adventure_passes_on_both() {
    let Some(v) = passes_on_both(
        "examples/adventure/adventure.ldh",
        &[
            ("A1", "pass", ""),
            ("A2", "pass", ""),
            ("A3", "pass", ""),
            ("A4", "pass", ""),
            ("A5", "pass", ""),
            ("A6", "pass", ""),
            ("A7", "pass", ""),
            ("A8", "pass", ""),
        ],
        None,
    ) else {
        return;
    };
    let interp: Vec<(&str, &str)> = v["result"]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["name"].as_str().unwrap_or(""),
                t["interp_status"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        interp,
        [
            ("A1", "pass"),
            ("A2", "pass"),
            ("A3", "pass"),
            ("A4", "pass"),
            ("A5", "pass"),
            ("A6", "rom-only"),
            ("A7", "rom-only"),
            ("A8", "rom-only"),
        ],
        "{v}"
    );
}

/// The RPG (leaf Vv0pGY): R8 and R9 drive it by keys alone, from power-on
/// through NEW GAME, a battle won and one fled (R8, whose first return
/// jumps the camera 14 ring columns in the Overworld's display-off first
/// tick), the save crystal, the inn, the START menu and a CONTINUE after a
/// power cycle (R9), and agree on both executors, as R10 does loading a
/// good save file and a damaged one (leaf aCwvdp). The others call game
/// code or write what the trace does not carry, so the ROM skips them by
/// name. R4 stopped the interpreter at `sav`, and the run exited 1, until
/// leaf aCwvdp ran it.
#[test]
#[ignore = "pre-release: the RPG's R8 and R9 run about nine seconds on gbcli"]
fn prerelease_the_rpg_agrees_on_both_where_the_rom_runs_its_tests() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (out, v) = ldh_test(
        &bin,
        "examples/rpg/rpg.ldh",
        "both",
        Some(PRERELEASE_WALL_GUARD),
    );
    assert_eq!(out.status.code(), Some(0), "{v}");
    let rows: Vec<(&str, &str, &str)> = v["result"]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["name"].as_str().unwrap_or(""),
                t["interp_status"].as_str().unwrap_or(""),
                t["rom"]["status"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("R1", "pass", "skipped"),
            ("R2", "pass", "skipped"),
            ("R3", "rom-only", "skipped"),
            ("R4", "pass", "skipped"),
            ("R5", "pass", "skipped"),
            ("R6", "pass", "skipped"),
            ("R7", "pass", "skipped"),
            ("S8", "pass", "skipped"),
            ("R8", "pass", "pass"),
            ("R9", "pass", "pass"),
            ("R10", "pass", "pass"),
        ],
        "{v}"
    );
    let r = &v["result"];
    assert_eq!(
        (r["fail"].as_u64(), r["diverged"].as_u64()),
        (Some(0), Some(0)),
        "{v}"
    );
}

/// About five seconds of gbcli: X2 to X7 run a thousand ticks and more.
#[test]
#[ignore = "pre-release: the scroller's tests run about five seconds on gbcli"]
fn prerelease_the_scroller_passes_on_both() {
    passes_on_both(
        "examples/scroller/scroller.ldh",
        &[
            ("X1", "pass", ""),
            ("X2", "pass", ""),
            ("X3", "pass", ""),
            ("X4", "pass", ""),
            ("X5", "pass", ""),
            ("X6", "pass", ""),
            ("X7", "pass", ""),
        ],
        Some(PRERELEASE_WALL_GUARD),
    );
}

/// The music app (leaf EugCo6) builds, and 77 of its 79 tests run on the
/// ROM through all four screens (M15 to M27, leaf BodBhJ: holding A on a
/// note in the paused creature view extends, shortens and moves it; M28 to
/// M35: the same on a later step of a longer note, which A alone leaves be;
/// M36 to M40, leaf paFffw: the band view's and the creature view's map
/// cells, read through `tile_at`; M41 to M53, leaf 0pGDRz: the three song
/// slots, each its own save slot with a fourth that remembers the last one
/// used, and the focused-row buttons of the Song and Band tabs and Flair; a test
/// reads `has_save` on the interpreter alone, so these use what a slot
/// restores instead; M54 to M56, leaf j36SUh: the chooser's, flair's and
/// options' map cells, each screen's own tileset, and since leaf zf5I2a the
/// tab bars; M79, leaf Ds2ieE: the Song tab's heroes, the scale's size and a
/// two-digit tempo; M57, a regression: the creature
/// view's costume is the trick of the pattern heard; M58 and M59, leaf aa7qmm: the
/// playhead's 2 px bar under load (M58 calls `refresh`, so it runs on the
/// interpreter only) and a change of view over a playing band; M60 and M61: a
/// turn to an untouched source and a plain press or B over an empty step mark
/// nothing; M62 to M66, leaf SvdQuG: the Play mark's focus, song mode's order
/// and loop, left and right in song mode, the twelfth dot and the number 12,
/// and the ninth to twelfth patterns' save (M63, M65 and M66 moved to
/// sixteen patterns, the sixteenth dot and the number 16, with patterns 9
/// to 16 saved, in leaf EMRlIt); M67 to M73, leaf L8OQkl: octave paging and
/// its `OCT` header, a note above the window, and the portrait's paper with the name's
/// margin; M74 to M76, leaf JRFIV2: the drum editor's icons, beat bars and pills,
/// the band roll's six lanes (M75 calls `refresh`) and the drum notes 4 to 6 saved;
/// M77, leaf OuWp9D: a song's notes in the band view at a scene's start, with no
/// edit first. A
/// sprite's part (M1, M10, M11, M14) and
/// `power_cycle` (M13) run on both since leaf h22o4w; an array's elements
/// since question 925 (a), compared every tick: M6 reads `tracks[0]`
/// (it was skipped by name), and M1, M4, M7, M10, M11, M13 and M14 read
/// elements below `piece`'s fields, which were judged on the
/// interpreter's state alone. The blocks are grouped by subject in
/// `tests_*.ldh`, so this list is the folder's sorted file order (tests_band,
/// tests_chooser, tests_drums, tests_flair, tests_held, tests_notes,
/// tests_options, tests_view), not the numbers' order (leaf `q0fn4I`).
#[test]
#[ignore = "pre-release: the music app's tests run about half a minute on gbcli, every element compared each tick"]
fn prerelease_the_music_app_passes_on_both() {
    passes_on_both(
        "crates/ldh-interp/tests/it/music_app",
        &[
            ("M1", "pass", ""),
            ("M2", "pass", ""),
            ("M3", "pass", ""),
            ("M4", "pass", ""),
            ("M5", "pass", ""),
            ("M13", "pass", ""),
            ("M36", "pass", ""),
            ("M37", "pass", ""),
            ("M38", "pass", ""),
            ("M40", "pass", ""),
            ("M58", "skipped", "it calls `refresh`, game code"),
            ("M59", "pass", ""),
            ("M60", "pass", ""),
            ("M61", "pass", ""),
            ("M62", "pass", ""),
            ("M63", "pass", ""),
            ("M64", "pass", ""),
            ("M65", "pass", ""),
            ("M66", "pass", ""),
            ("M77", "pass", ""),
            ("M78", "pass", ""),
            ("M10", "pass", ""),
            ("M51", "pass", ""),
            ("M54", "pass", ""),
            ("M22", "pass", ""),
            ("M74", "pass", ""),
            ("M75", "skipped", "it calls `refresh`, game code"),
            ("M76", "pass", ""),
            ("M67", "pass", ""),
            ("M68", "pass", ""),
            ("M69", "pass", ""),
            ("M72", "pass", ""),
            ("M11", "pass", ""),
            ("M14", "pass", ""),
            ("M52", "pass", ""),
            ("M53", "pass", ""),
            ("M55", "pass", ""),
            ("M57", "pass", ""),
            ("M25", "pass", ""),
            ("M26", "pass", ""),
            ("M27", "pass", ""),
            ("M29", "pass", ""),
            ("M30", "pass", ""),
            ("M31", "pass", ""),
            ("M32", "pass", ""),
            ("M33", "pass", ""),
            ("M34", "pass", ""),
            ("M6", "pass", ""),
            ("M7", "pass", ""),
            ("M8", "pass", ""),
            ("M9", "pass", ""),
            ("M15", "pass", ""),
            ("M16", "pass", ""),
            ("M17", "pass", ""),
            ("M18", "pass", ""),
            ("M19", "pass", ""),
            ("M20", "pass", ""),
            ("M21", "pass", ""),
            ("M23", "pass", ""),
            ("M24", "pass", ""),
            ("M28", "pass", ""),
            ("M35", "pass", ""),
            ("M12", "pass", ""),
            ("M41", "pass", ""),
            ("M42", "pass", ""),
            ("M43", "pass", ""),
            ("M44", "pass", ""),
            ("M45", "pass", ""),
            ("M46", "pass", ""),
            ("M47", "pass", ""),
            ("M48", "pass", ""),
            ("M49", "pass", ""),
            ("M50", "pass", ""),
            ("M56", "pass", ""),
            ("M79", "pass", ""),
            ("M39", "pass", ""),
            ("M70", "pass", ""),
            ("M71", "pass", ""),
            ("M73", "pass", ""),
        ],
        Some(PRERELEASE_WALL_GUARD),
    );
}

const COUNTER: &str = "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  loop { yield }
}
start S
test T \"n counts the ticks\" {
  tick 5
  expect n == 5
}
";

/// The ROM is built from a mutant whose third tick adds 2, the
/// interpreter runs the original: the run reports the divergence at the
/// state after that tick, `vars.n`, 3 against 4, and fails.
#[test]
fn a_mutant_rom_is_reported_as_a_divergence_with_its_tick_and_field() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-on-rom-mutant");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parse = |text: &str| vec![ldh_syntax::check("g.ldh", text)];
    let mutant = COUNTER.replace("n +%= 1", "if n == 2 { n +%= 2 } else { n +%= 1 }");
    let mparses = parse(&mutant);
    let mchecked = ldh_check::check(&mparses);
    assert!(mchecked.runnable().is_some());
    let (lir, asm) =
        ldh::build::lower_and_emit(&bin, "g.ldh", &mchecked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let mut companion = ldh::test_rom::RomCompanion::new(
        "g.ldh",
        &bin,
        &work,
        &rom,
        &lir,
        mchecked.runnable().unwrap(),
    )
    .unwrap();
    let parses = parse(COUNTER);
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
    let r = &run.reports[0];
    assert_eq!(r.outcome, ldh_interp::TestOutcome::Passed);
    match &r.rom {
        Some(RomOutcome::Diverged {
            tick,
            path,
            interpreter,
            rom,
        }) => {
            assert_eq!((*tick, path.as_str()), (3, "vars.n"));
            assert_eq!((interpreter.as_str(), rom.as_str()), ("3", "4"));
        }
        other => panic!("{other:?}"),
    }
    let text = ldh::test_verb::report_text(&run, On::Both);
    assert!(
        text.starts_with("T diverged \"n counts the ticks\"\n"),
        "{text}"
    );
    assert!(
        text.contains("  rom: at tick 3, vars.n is 3 on the interpreter and 4 on the ROM\n"),
        "{text}"
    );
    assert!(
        text.contains("1 test on both: 0 pass, 0 fail, 1 diverged"),
        "{text}"
    );
}

/// The unmutated ROM agrees: the mutant's divergence is the ROM's own.
#[test]
fn the_same_counter_on_its_own_rom_passes_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-on-rom-counter");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("g.ldh"), COUNTER).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "rom"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert_eq!(
        text,
        "T pass \"n counts the ticks\"\n1 test on rom: 1 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error\n"
    );
}

/// A program the backend refuses builds no ROM: each test is reported on
/// the ROM as an error naming the refusal, never a pass, and the run
/// answers no. The refusal comes before gbcli is needed.
#[test]
fn a_program_the_backend_refuses_is_reported_test_by_test() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-on-rom-refused");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A `saved` var holding a union whose variant holds text: a union's
    // payload area is shared by every variant, so the record's text
    // transform would read another variant's field as a glyph count
    // (question 996's applied call; leaf RRtGwB). Before it, the example
    // was a `saved` text, which that leaf built.
    let src = "game G { target: dmg, edition: 1, sram: 8192 }
union U { A, B(name: text) }
var best: u8 = 0 saved
var u: U = U.A saved
scene S {
  loop { yield }
}
start S
test A \"best starts at 0\" {
  expect best == 0
}
";
    std::fs::write(dir.join("g.ldh"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", "/nonexistent/gbcli")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.starts_with("A error \"best starts at 0\"\n  interp: pass, rom: error\n"),
        "{text}"
    );
    let why = "  rom: the backend does not build the program: g.ldh:4: the backend does not \
               lower a `saved` var holding a union whose variant holds text (05 ▸ Save/SRAM) yet\n";
    assert!(text.contains(why), "{text}");
}

/// The trap the Lantern DX report spent the longest on (its finding 9): a
/// `say` whose page wraps types its second row after the first lands, and
/// `shown(t)` of the first row is true then; a press right after is a
/// rush, not the page's A, and is lost. The test fails on both executors.
/// A `tick 3` lets a short second row finish and its ▼ land, and the same
/// press ends the say; polling `shown("▼")` is the settle for a row of any
/// length. Both pass on both executors (the help page states them).
const SETTLE: &str = r#"game Settle { target: dmg, edition: 1 }
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say "THE STOVE IS COLD. X"
  done = 1
  wait 100
}
start S
test T "a press right after shown is lost" in S {
  expect within 60: shown("THE STOVE IS COLD.")
  press a
  expect done == 1
}
test U "tick 3 settles it" in S {
  expect within 60: shown("THE STOVE IS COLD.")
  tick 3
  press a
  expect done == 1
}
test V "the more glyph settles it" in S {
  expect within 60: shown("THE STOVE IS COLD.")
  expect within 30: shown("▼")
  press a
  expect done == 1
}
"#;

#[test]
fn a_press_right_after_shown_is_lost_and_a_settle_tick_fixes_it() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-on-rom-settle");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parses = vec![ldh_syntax::check("g.ldh", SETTLE)];
    let checked = ldh_check::check(&parses);
    let (lir, asm) =
        ldh::build::lower_and_emit(&bin, "g.ldh", &checked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let mut companion = ldh::test_rom::RomCompanion::new(
        "g.ldh",
        &bin,
        &work,
        &rom,
        &lir,
        checked.runnable().unwrap(),
    )
    .unwrap();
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
    let [t, u, v] = run.reports.as_slice() else {
        panic!("three tests: {:#?}", run.reports);
    };
    assert!(matches!(t.outcome, TestOutcome::Failed(_)), "{t:#?}");
    assert_eq!(t.rom, Some(RomOutcome::Agreed), "the ROM agrees: {t:#?}");
    assert_eq!(u.outcome, TestOutcome::Passed, "{u:#?}");
    assert_eq!(u.rom, Some(RomOutcome::Agreed), "the ROM agrees: {u:#?}");
    assert_eq!(v.outcome, TestOutcome::Passed, "{v:#?}");
    assert_eq!(v.rom, Some(RomOutcome::Agreed), "the ROM agrees: {v:#?}");
}
