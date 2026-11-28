//! Leaf qMT4Z1: `show_at`, `scroll_x_at` and `scroll_y_at` on the ROM side
//! of `ldh test` (07 ▸ `ldh test`, Revision 1557). The interpreter answers
//! each from the bands the last tick filled; the ROM answers from gbcli's
//! `drawn` lines (LCDC, SCX and SCY as each line began) of the frame that
//! tick published, so a read agrees on both or diverges by name, and a
//! read the ROM cannot make (before the first tick, on a tick the display
//! was off) is skipped with the reason, never guessed. The builds need
//! gbcli: without one the cases say so and pass.

use std::path::Path;

use ldh_interp::{
    Companion, Control, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport, run_tests_placed,
};

use crate::rv102_probes::gbcli;

/// The scene sets a `show` band (a wipe), a `scroll.x` band and a
/// `scroll.y` band on lines of their own; `t` counts the ticks.
const HEAD: &str = "game G { target: dmg, edition: 1 }
let ROAD: u8[4] = [1, 2, 3, 4]
var t: u8 = 0
raster veil show {
  lines 8..16: false
  lines 20..24: t >= 2
}
raster road scroll.x {
  lines 40..48: ROAD[line & 3] +% t
}
raster lift scroll.y {
  lines 60..64: t
}
scene S {
  raster veil
  raster road
  raster lift
  loop {
    t = t + 1
    yield
  }
}
scene Bare {
  camera = (24, 40)
  loop { yield }
}
scene Cutting {
  raster veil
  raster lift
  cut {
    t = 7
  }
  loop { yield }
}
start S
";

/// Tests read per line: the lines a band names and the ones it leaves, the
/// first and last of the screen, and the same read in a wait.
const TESTS: &str = "test Show \"show_at per line\" in S {
  tick 1
  expect !show_at(8)
  expect !show_at(15)
  expect show_at(16)
  expect show_at(7)
  expect show_at(0)
  expect show_at(143)
  expect !show_at(20)
  tick 1
  expect show_at(20)
  expect show_at(23)
  expect show_at(24)
}
test Scroll \"scroll_x_at and scroll_y_at per line\" in S {
  tick 1
  expect scroll_x_at(40) == 2
  expect scroll_x_at(41) == 3
  expect scroll_x_at(39) == 0
  expect scroll_x_at(0) == 0
  expect scroll_x_at(143) == 0
  expect scroll_y_at(60) == 1
  expect scroll_y_at(59) == 0
  tick 1
  expect scroll_y_at(63) == 2
  expect scroll_x_at(47) == 6
}
test Wait \"a read in a wait\" in S {
  tick 1
  expect within 4: show_at(20)
  expect within 2: scroll_y_at(61) == 3
}
test Own \"a scene with no band reads the camera\" in Bare {
  tick 1
  expect show_at(50)
  expect scroll_x_at(50) == 24
  expect scroll_y_at(143) == 40
}
test Early \"before any tick\" in S {
  expect show_at(10)
}
test Dark \"a read on a tick the display was off for\" in Cutting {
  tick 1
  expect !show_at(8)
  expect show_at(20)
  expect scroll_y_at(61) == 7
}
";

/// The reports of `TESTS` run on `HEAD`'s interpreter beside the ROM built
/// from `mutant` (the same program for none).
fn on_both(name: &str, mutant: Option<&str>) -> Option<Vec<TestReport>> {
    on_both_of(name, (HEAD, TESTS), mutant)
}

/// `on_both` for another program: its `head` and its `tests`.
fn on_both_of(
    name: &str,
    (head, tests): (&str, &str),
    mutant: Option<&str>,
) -> Option<Vec<TestReport>> {
    // The library's build finds gbcli by LDH_GBCLI alone (ldh::build::gbcli).
    gbcli()?;
    std::env::var_os("LDH_GBCLI")?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("test-on-rom-lines-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |file: &str, head: &str| {
        let at = dir.join(file);
        std::fs::write(&at, format!("{head}{tests}")).unwrap();
        at.to_str().unwrap().to_owned()
    };
    let opath = write("g.ldh", head);
    let mpath = mutant.map_or_else(|| opath.clone(), |m| write("m.ldh", m));
    let mgame = ldh::game::load(&mpath, None).unwrap();
    let mchecked = ldh::game::check(&mpath, &mgame).unwrap();
    let mut rom = ldh::test_rom::build_for_tests(&mpath, &mgame, &mchecked).unwrap();
    let game = ldh::game::load(&opath, None).unwrap();
    let checked = ldh::game::check(&opath, &game).unwrap();
    let placement = ldh::shot::placement_for(&opath, &checked, None).unwrap();
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let companion = rom.companion().expect("the ROM builds");
    let run = run_tests_placed(
        &checked,
        &options,
        &placement,
        &ldh_interp::NoFiles,
        &mut || Control::Go,
        Some(companion as &mut dyn Companion),
    )
    .unwrap();
    Some(run.reports)
}

fn rom<'r>(reports: &'r [TestReport], name: &str) -> &'r RomOutcome {
    let r = reports.iter().find(|r| r.name == name).unwrap();
    r.rom.as_ref().unwrap()
}

/// The path both sides name and each side's value of a divergence.
fn diverged(r: &RomOutcome) -> (&str, &str, &str) {
    match r {
        RomOutcome::Diverged {
            path,
            interpreter,
            rom,
            ..
        } => (path, interpreter, rom),
        other => panic!("{other:?}"),
    }
}

/// The smoke: every read agrees on a ROM built from the same program.
#[test]
fn each_line_read_agrees_on_both() {
    let Some(reports) = on_both("agree", None) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    for name in ["Show", "Scroll", "Wait", "Own"] {
        assert_eq!(rom(&reports, name), &RomOutcome::Agreed, "{name}");
    }
}

/// A band that blanks other lines than the interpreter's: the read diverges
/// at the first line they differ on, naming the read and each side's value.
#[test]
#[ignore = "pre-release: a mutant ROM build and run"]
fn prerelease_a_show_band_on_other_lines_diverges_by_name() {
    let Some(reports) = on_both(
        "show-mutant",
        Some(&HEAD.replace("lines 8..16", "lines 9..16")),
    ) else {
        return;
    };
    assert_eq!(
        diverged(rom(&reports, "Show")),
        ("show_at(8)", "false", "true"),
        "{reports:?}"
    );
}

#[test]
#[ignore = "pre-release: two mutant ROM builds and runs"]
fn prerelease_a_scroll_band_of_other_values_diverges_by_name() {
    let Some(reports) = on_both(
        "scroll-mutant",
        Some(&HEAD.replace("[1, 2, 3, 4]", "[1, 9, 3, 4]")),
    ) else {
        return;
    };
    assert_eq!(
        diverged(rom(&reports, "Scroll")),
        ("scroll_x_at(41)", "3", "10"),
        "{reports:?}"
    );
    let reports = on_both(
        "lift-mutant",
        Some(&HEAD.replace("lines 60..64: t", "lines 60..64: t +% 1")),
    )
    .unwrap();
    assert_eq!(
        diverged(rom(&reports, "Scroll")),
        ("scroll_y_at(60)", "1", "2"),
        "{reports:?}"
    );
}

/// Before the first tick no tick has published a frame: the ROM cannot say
/// what a line shows, so the test is skipped there with that reason.
#[test]
#[ignore = "pre-release: a ROM build and run"]
fn prerelease_a_read_before_the_first_tick_is_skipped_with_the_reason() {
    let Some(reports) = on_both("tick0", None) else {
        return;
    };
    match rom(&reports, "Early") {
        RomOutcome::Skipped { why, .. } => {
            assert!(
                why.contains("show_at") && why.contains("first tick"),
                "{why}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A tick the display was off for (a `cut`, or a scene's first tick) is
/// read from the frames the LCD draws once it is on again: the first is
/// blank by hardware, the second is the tick's picture, as for any tick.
#[test]
#[ignore = "pre-release: a ROM build and run"]
fn prerelease_a_read_on_a_tick_the_display_was_off_for_agrees() {
    let Some(reports) = on_both("cut", None) else {
        return;
    };
    assert_eq!(rom(&reports, "Dark"), &RomOutcome::Agreed);
    // The same cut with a band that blanks line 9, not 8, diverges there.
    let mutant = HEAD.replace("lines 8..16", "lines 9..16");
    let reports = on_both("cut-mutant", Some(&mutant)).unwrap();
    assert_eq!(
        diverged(rom(&reports, "Dark")),
        ("show_at(8)", "false", "true"),
        "{reports:?}"
    );
}

/// A tick that takes several frames (a lag) publishes at the first VBlank
/// after its stop all the same: the picture is the second frame to complete
/// after the stop, not the second tick's run.
#[test]
#[ignore = "pre-release: a ROM build and run"]
fn prerelease_a_lagging_tick_is_read_from_its_own_frame() {
    let head = "game G { target: dmg, edition: 1 }
var t: u8 = 0
var spin: u16 = 0
raster veil show {
  lines 8..16: t >= 2
}
raster road scroll.x {
  lines 40..48: t
}
proc burn(n: u16) {
  for i in 0..n { spin +%= i }
}
scene S {
  raster veil
  raster road
  loop {
    t = t + 1
    if t == 2 { burn(6000) }
    yield
  }
}
start S
";
    let tests = "test Lag \"reads around a long tick\" in S {
  tick 1
  expect !show_at(8)
  expect scroll_x_at(41) == 1
  tick 1
  expect show_at(8)
  expect scroll_x_at(41) == 2
  tick 1
  expect scroll_x_at(41) == 3
  tick 2
  expect scroll_x_at(41) == 5
}
";
    let Some(reports) = on_both_of("lag", (head, tests), None) else {
        return;
    };
    assert_eq!(rom(&reports, "Lag"), &RomOutcome::Agreed, "{reports:?}");
}

/// A few M-cycles of work that cannot change the picture must not move a
/// line read to another tick's frame (leaf LNiXGK).
#[test]
#[ignore = "pre-release: five ROM builds and line-read drains"]
fn prerelease_a_line_read_does_not_depend_on_a_few_m_cycles_of_tick_work() {
    let tests = "test Shift \"the same picture while the tick cost shifts\" in S {
  tick 1
  expect scroll_x_at(41) == 1
  tick 1
  expect scroll_x_at(41) == 2
  tick 1
  expect scroll_x_at(41) == 3
  tick 1
  expect scroll_x_at(41) == 4
}
";
    for shift in [0, 5, 6, 10, 11] {
        let head = format!(
            "game G {{ target: dmg, edition: 1 }}
var t: u8 = 0
var spin: u16 = 0
raster road scroll.x {{
  lines 40..48: t
}}
proc burn(n: u16) {{
  for i in 0..n {{ spin +%= 1 }}
}}
scene S {{
  raster road
  loop {{
    burn({shift})
    t = t + 1
    yield
  }}
}}
start S
"
        );
        let Some(reports) =
            on_both_of(&format!("same-picture-shift-{shift}"), (&head, tests), None)
        else {
            return;
        };
        assert_eq!(
            rom(&reports, "Shift"),
            &RomOutcome::Agreed,
            "burn({shift}): {reports:?}"
        );
    }
}

/// The scratch folders two ROM builds in one process make are two folders,
/// even in the same clock tick: parallel tests shared one by pid and
/// nanoseconds, and a build or a drop removed another's ROM.
#[test]
fn scratch_folders_made_in_a_burst_are_distinct() {
    let made: std::collections::HashSet<_> = (0..2000)
        .map(|_| ldh::build::scratch_dir("ldh-probe"))
        .collect();
    assert_eq!(made.len(), 2000);
}
