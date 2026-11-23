//! Leaf aCwvdp: a test's `sav "file"` (07 ▸ `ldh test`) loads a battery
//! save into the interpreter's save memory, the `.sav` image ldh-ir's
//! `sav` module defines (05 ▸ Save/SRAM), from where it stands: what
//! `has_save` and `restore` read from then on, across a `power_cycle`. The
//! host reads the file (`SavFiles`), handed the path as the string's value
//! and the file the statement is written in; a file it cannot read, one
//! whose size is not the game's save RAM, and a game with no save RAM
//! stop the test by name. A companion beside the interpreter is handed the
//! same bytes.

use std::cell::RefCell;

use ldh_interp::{
    Companion, Control, Placement, RomOutcome, RunError, STEPS_PER_TICK, SavFiles, SavProblem,
    TestOptions, TestOutcome, TestReport, run_tests, run_tests_placed,
};
use ldh_ir::sav::{Image, Layout};
use ldh_ir::{Button, TraceRecord};

use crate::support::{check, parse_clean};

const GAME: &str = "\
game G { target: dmg, edition: 1, sram: 8192 }
union U { A, B(name: text) }
var best: u16 = 0 saved
var u: U = U.A saved
var seen: bool = false
scene S {
  every frame {
    seen = has_save(0)
  }
}
start S
";

/// A good save of `best` = `value` in slot 0, under the layout the game
/// derives itself (one record, `best`'s two bytes).
fn good(value: u16) -> Vec<u8> {
    let files = parse_clean("t.ldh", GAME);
    let checked = check(&files);
    let typed = checked.runnable().expect("the game checks");
    let tag = crate::sav_image::tag_of(typed, "best");
    let layout = Layout::of(8192, None, &[2]).expect("a layout");
    let mut img = Image::blank(8192);
    assert!(img.save(layout, 0, &[(tag, value.to_le_bytes().to_vec())]));
    assert!(img.has_save(0));
    img.bytes().to_vec()
}

/// [`good`] with its first value byte flipped, so the slot's checksum no
/// longer holds.
fn flipped() -> Vec<u8> {
    let mut bytes = good(777);
    let layout = Image::from_bytes(bytes.clone()).header_layout().unwrap();
    let first_value = usize::from(layout.slot_at(0).unwrap()) + 4;
    bytes[first_value] ^= 0xFF;
    assert!(!Image::from_bytes(bytes.clone()).has_save(0));
    bytes
}

/// The host's files: `good.sav`, `flipped.sav` and `short.sav` (100
/// bytes); any other path is unreadable. Each read is logged.
struct Files {
    reads: RefCell<Vec<(String, String)>>,
}

impl Files {
    fn new() -> Files {
        Files {
            reads: RefCell::new(Vec::new()),
        }
    }
}

impl SavFiles for Files {
    fn read(&self, file: &str, path: &str) -> Result<Vec<u8>, String> {
        self.reads
            .borrow_mut()
            .push((file.to_owned(), path.to_owned()));
        match path {
            "good.sav" => Ok(good(777)),
            "flipped.sav" => Ok(flipped()),
            "short.sav" => Ok(vec![0; 100]),
            _ => Err(format!("no file {path}")),
        }
    }
}

fn run(game: &str, body: &str, files: &Files, rom: Option<&mut dyn Companion>) -> TestReport {
    let source = format!("{game}\n{body}");
    let parses = parse_clean("t.ldh", &source);
    let checked = check(&parses);
    let errors: Vec<_> = (checked.diagnostics.iter())
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let mut reports = run_tests_placed(
        &checked,
        &options,
        &Placement::default(),
        files,
        &mut || Control::Go,
        rom,
    )
    .unwrap()
    .reports;
    assert_eq!(reports.len(), 1);
    reports.remove(0)
}

fn outcome(body: &str) -> TestOutcome {
    run(GAME, body, &Files::new(), None).outcome
}

#[test]
fn a_sav_is_what_has_save_and_restore_read() {
    let body = "test T \"t\" {
  tick 1
  expect !seen
  sav \"good.sav\"
  tick 1
  expect seen
  let ok = restore(0)
  expect ok && best == 777
}
";
    assert_eq!(outcome(body), TestOutcome::Passed);
}

/// The file replaces the save memory whole: a save the test made is gone,
/// and so is a value the image has no record for (a union holding text,
/// kept beside the image for the run alone: a `.sav` never carries it,
/// question 772).
#[test]
fn a_sav_replaces_the_save_the_test_made() {
    let body = "test T \"t\" {
  set best = 5
  set u = U.B(name: \"Z\")
  save(0)
  tick 1
  expect seen
  sav \"flipped.sav\"
  tick 1
  expect !seen
  sav \"good.sav\"
  let ok = restore(0)
  expect ok && best == 777 && u is .B
}
";
    // `u` keeps its own value: the file restores only `best`.
    assert_eq!(outcome(body), TestOutcome::Passed);
    let beside = "test T \"t\" {
  set u = U.B(name: \"Z\")
  save(0)
  set u = U.A
  sav \"good.sav\"
  let ok = restore(0)
  expect ok && u is .A
}
";
    assert_eq!(outcome(beside), TestOutcome::Passed);
}

#[test]
fn the_loaded_save_survives_a_power_cycle() {
    let body = "test T \"t\" {
  sav \"good.sav\"
  power_cycle
  tick 1
  expect seen && best == 0
  let ok = restore(0)
  expect ok && best == 777
}
";
    assert_eq!(outcome(body), TestOutcome::Passed);
}

/// The host is handed the string's value, escapes read, and the file the
/// statement is in, as the checker names it, to resolve the path from.
#[test]
fn the_host_is_handed_the_path_and_the_file_it_is_written_in() {
    let files = Files::new();
    let body = "test T \"t\" {\n  sav \"dir\\\\one.sav\"\n}\n";
    let _ = run(GAME, body, &files, None);
    assert_eq!(
        files.reads.into_inner(),
        [("t.ldh".to_owned(), "dir\\one.sav".to_owned())]
    );
}

#[test]
fn a_file_the_host_cannot_read_stops_the_test_by_name() {
    match outcome("test T \"t\" {\n  tick 1\n  sav \"gone.sav\"\n  tick 1\n}\n") {
        TestOutcome::Stopped {
            at: Some(at),
            error: e @ RunError::Sav { .. },
        } => {
            assert_eq!(at.text, "sav \"gone.sav\"");
            assert_eq!(
                e,
                RunError::Sav {
                    path: "gone.sav".into(),
                    problem: SavProblem::Unreadable("no file gone.sav".into()),
                }
            );
            assert_eq!(
                e.to_string(),
                "`sav \"gone.sav\"` loads no save: no file gone.sav"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_of_another_size_than_the_save_ram_stops_the_test() {
    match outcome("test T \"t\" {\n  sav \"short.sav\"\n}\n") {
        TestOutcome::Stopped {
            error: e @ RunError::Sav { .. },
            ..
        } => {
            assert_eq!(
                e,
                RunError::Sav {
                    path: "short.sav".into(),
                    problem: SavProblem::Size {
                        bytes: 100,
                        sram: 8192
                    },
                }
            );
            assert_eq!(
                e.to_string(),
                "`sav \"short.sav\"` holds 100 bytes, but the game's save RAM is 8192 \
                 (`game { sram: 8192 }`)"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A game that declares no save RAM has no battery to load into (the ROM
/// builds a cartridge with none), whatever the file holds.
#[test]
fn a_game_with_no_save_ram_stops_at_sav() {
    let game = "game G { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n";
    let files = Files::new();
    match run(
        game,
        "test T \"t\" {\n  sav \"good.sav\"\n}\n",
        &files,
        None,
    )
    .outcome
    {
        TestOutcome::Stopped {
            error: e @ RunError::Sav { .. },
            ..
        } => {
            assert_eq!(
                e,
                RunError::Sav {
                    path: "good.sav".into(),
                    problem: SavProblem::NoSaveRam,
                }
            );
            assert_eq!(
                e.to_string(),
                "`sav \"good.sav\"` loads a save, but the game declares no save RAM \
                 (`game { sram: … }`)"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// `run_tests`, which has no host to read files, stops at a `sav` by name
/// (it stopped as a construct not run yet before this leaf).
#[test]
fn a_run_with_no_host_files_stops_at_sav() {
    let source = format!("{GAME}\ntest T \"t\" {{\n  sav \"good.sav\"\n}}\n");
    let parses = parse_clean("t.ldh", &source);
    let checked = check(&parses);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    match &reports[0].outcome {
        TestOutcome::Stopped {
            error:
                RunError::Sav {
                    problem: SavProblem::Unreadable(why),
                    ..
                },
            ..
        } => assert_eq!(why, "this run reads no files"),
        other => panic!("{other:?}"),
    }
}

// ---- the companion ----------------------------------------------------------

const LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" }
}"#;

/// A machine that agrees with every record, and keeps the batteries it is
/// handed; `loads` false leaves `load_battery` the trait's own.
struct Agreeing {
    layout: ldh_ir::Layout,
    loaded: Vec<Vec<u8>>,
    loads: bool,
}

impl Agreeing {
    fn new(loads: bool) -> Agreeing {
        Agreeing {
            layout: ldh_ir::Layout::from_json(LAYOUT).unwrap(),
            loaded: Vec::new(),
            loads,
        }
    }
}

impl Companion for Agreeing {
    fn layout(&self) -> &ldh_ir::Layout {
        &self.layout
    }
    fn begin(&mut self, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn tick(&mut self, _: &[Button], _: &TraceRecord, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn power_cycle(&mut self, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn load_battery(&mut self, bytes: &[u8]) -> Result<(), RomOutcome> {
        if !self.loads {
            return Err(RomOutcome::Skipped {
                at: None,
                why: "no".into(),
            });
        }
        self.loaded.push(bytes.to_vec());
        Ok(())
    }
}

/// The companion is handed the bytes the interpreter loaded, after the
/// size check, so both machines hold the same save RAM from there.
#[test]
fn the_companion_is_handed_the_same_bytes() {
    let body = "test T \"t\" {\n  tick 1\n  sav \"good.sav\"\n  power_cycle\n  tick 1\n}\n";
    let mut rom = Agreeing::new(true);
    let report = run(GAME, body, &Files::new(), Some(&mut rom));
    assert_eq!(report.outcome, TestOutcome::Passed);
    assert_eq!(report.rom, Some(RomOutcome::Agreed));
    assert_eq!(rom.loaded, [good(777)]);
}

/// A file the interpreter refuses reaches no companion.
#[test]
fn a_refused_file_reaches_no_companion() {
    let body = "test T \"t\" {\n  sav \"short.sav\"\n}\n";
    let mut rom = Agreeing::new(true);
    let report = run(GAME, body, &Files::new(), Some(&mut rom));
    assert!(
        matches!(
            report.outcome,
            TestOutcome::Stopped {
                error: RunError::Sav {
                    problem: SavProblem::Size { .. },
                    ..
                },
                ..
            }
        ),
        "{:?}",
        report.outcome
    );
    assert!(rom.loaded.is_empty());
}

/// A companion that cannot load one ends its run there, as one that
/// cannot power-cycle does; the trait's own answer skips the test.
#[test]
fn a_companion_that_cannot_load_a_save_ends_its_run() {
    let body = "test T \"t\" {\n  sav \"good.sav\"\n  tick 1\n}\n";
    let mut rom = Agreeing::new(false);
    let report = run(GAME, body, &Files::new(), Some(&mut rom));
    assert_eq!(report.outcome, TestOutcome::Passed);
    assert_eq!(
        report.rom,
        Some(RomOutcome::Skipped {
            at: None,
            why: "no".into()
        })
    );
}
