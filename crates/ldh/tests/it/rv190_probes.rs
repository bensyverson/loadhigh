//! Review rv190's probes of leaf h22o4w (`power_cycle` and a sprite's part
//! on `ldh test --on rom`), as rv162_probes.rs runs the two sides.

use std::path::Path;

use ldh_interp::{
    Companion, Control, Observation, RomOutcome, STEPS_PER_TICK, TestOptions, TestOutcome,
    TestReport, run_tests_on,
};
use ldh_ir::{Button, Layout, TraceRecord};

use crate::rv102_probes::gbcli;

/// The interpreter's run of `game`'s tests beside the ROM built from
/// `rom_src`.
fn beside(name: &str, game: &str, rom_src: &str) -> Option<Vec<TestReport>> {
    beside_lying(name, game, rom_src, None)
}

/// The companion with the power-on record it is given at a `power_cycle`
/// changed in `var` (to 99), as a ROM that powers on wrong would differ.
struct Lying {
    inner: ldh::test_rom::RomCompanion,
    var: Option<&'static str>,
}

impl Companion for Lying {
    fn layout(&self) -> &Layout {
        self.inner.layout()
    }
    fn begin(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        self.inner.begin(power_on)
    }
    fn tick(
        &mut self,
        held: &[Button],
        before: &TraceRecord,
        after: &TraceRecord,
    ) -> Result<(), RomOutcome> {
        self.inner.tick(held, before, after)
    }
    fn observe(&mut self, ticks: u32, o: Observation) -> Result<(), RomOutcome> {
        self.inner.observe(ticks, o)
    }
    fn power_cycle(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        let mut record = power_on.clone();
        if let Some(var) = self.var {
            record.vars.insert(var.to_owned(), 99);
        }
        self.inner.power_cycle(&record)
    }
    fn finish(&mut self) -> Result<(), RomOutcome> {
        self.inner.finish()
    }
    fn end(&mut self) {
        self.inner.end();
    }
}

/// [`beside`], the companion lying about `var` at a `power_cycle`.
fn beside_lying(
    name: &str,
    game: &str,
    rom_src: &str,
    var: Option<&'static str>,
) -> Option<Vec<TestReport>> {
    let bin = gbcli()?;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv190-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let parse = |text: &str| vec![ldh_syntax::check("g.ldh", text)];
    let mparses = parse(rom_src);
    let mchecked = ldh_check::check(&mparses);
    let mtyped = mchecked.runnable().expect("the ROM's source checks");
    let (lir, asm) =
        ldh::build::lower_and_emit(&bin, "g.ldh", &mchecked, &ldh_opt::Passes::default()).unwrap();
    let rom = work.join("g.gb");
    if let Err(e) = ldh_gbcli::build_asm(&bin, &work.join("build"), &asm, &rom) {
        panic!("{e:?}");
    }
    let inner = ldh::test_rom::RomCompanion::new("g.ldh", &bin, &work, &rom, &lir, mtyped).unwrap();
    let mut companion = Lying { inner, var };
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

/// A button held across a power cycle: gbcli keeps the key held; the
/// interpreter's harness keeps it held (07 ▸ `ldh test`: a button held by
/// `hold … until` before a `release` stays held across it, since a power
/// cycle lifts no finger). `press` and `hold … for` let go after their
/// ticks, so neither holds a button into the cycle (leaf `Oip0GD`: the
/// probe once pressed, and both sides rightly counted 0). Power-on starts
/// with no previous sample, so the held button is a press on the first
/// tick after the cycle, and only then (04 ▸ Phase 1 latches input).
const EDGE: &str = "game G { target: dmg, edition: 1 }
var down: u8 = 0
var edges: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    if held.a { down +%= 1 }
    if pressed.a { edges +%= 1 }
  }
  loop { yield }
}
start S
test E \"held across a cycle\" {
  hold a until down >= 2 within 5
  expect down == 2 && edges == 1
  power_cycle
  expect down == 0 && edges == 0
  tick 1
  expect down == 1 && edges == 1
  tick 2
  expect down == 3 && edges == 1
  release a
  tick 2
  expect down == 3 && edges == 1
}
";

#[test]
fn a_button_held_through_a_power_cycle_agrees() {
    let Some(r) = beside("edge", EDGE, EDGE) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(r[0].outcome, TestOutcome::Passed, "{:?}", r[0]);
    assert_eq!(r[0].rom, Some(RomOutcome::Agreed), "{:?}", r[0]);
}

/// A test `in` a scene other than `start`: the interpreter's power cycle
/// goes to the start scene; the ROM was built to power on in the test's.
const OTHER: &str = "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  every frame { n +%= 1 }
  loop { yield }
}
scene B {
  every frame { n +%= 2 }
  loop { yield }
}
start A
test O \"cycle in B\" in B {
  tick 2
  power_cycle
  tick 2
  expect n == 2
}
";

/// A test that ends at its `power_cycle` runs no tick after it, so only
/// the comparison at the end of `RomCompanion::power_cycle` checks the
/// ROM's power-on state (review rv190 F2): a record that differs there is
/// a divergence at tick 0, never an agreement.
#[test]
fn the_power_on_state_after_a_cycle_is_compared_with_no_tick_after_it() {
    let game = "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n +%= 1 }
  loop { yield }
}
start S
test E \"ends at a cycle\" {
  tick 2
  power_cycle
}
";
    let Some(honest) = beside_lying("honest", game, game, None) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(honest[0].rom, Some(RomOutcome::Agreed), "{:?}", honest[0]);
    let liar = beside_lying("lying", game, game, Some("n")).unwrap();
    match &liar[0].rom {
        Some(RomOutcome::Diverged { tick, path, .. }) => {
            assert_eq!((*tick, path.as_str()), (0, "vars.n"), "{:?}", liar[0]);
        }
        other => panic!("{other:?}"),
    }
}

/// `ldh test --on both --json` of `source`'s tests.
fn both(name: &str, source: &str) -> Option<serde_json::Value> {
    let bin = gbcli()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv190-{name}-cli"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.ldh"), source).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "test",
            dir.join("p.ldh").to_str().unwrap(),
            "--on",
            "both",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    Some(serde_json::from_str(text.trim()).unwrap())
}

#[test]
fn a_power_cycle_in_a_test_in_another_scene_agrees() {
    let Some(v) = both("other", OTHER) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(v["result"]["tests"][0]["rom"]["status"], "pass", "{v}");
}

/// The cycle from another scene keeps the battery's RAM written there
/// and powers on in `start`.
const OTHER_KEPT: &str = "game G { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 1 saved
var seen: u8 = 0
var got: bool = false
scene A {
  got = restore(0)
  every frame { seen = 1 }
  loop { yield }
}
scene B {
  best = 9
  save(0)
  every frame { seen = 2 }
  loop { yield }
}
start A
test K \"cycle in B keeps the save\" in B {
  tick 3
  expect best == 9 && seen == 2
  power_cycle
  tick 3
  expect got && best == 9 && seen == 1
}
";

/// A button held across a cycle from another scene: the held key is
/// compared at every tick after it, as in EDGE, and counted in the start
/// scene the cycle powers on in, a press on its first tick.
const OTHER_HELD: &str = "game G { target: dmg, edition: 1 }
var down: u8 = 0
var edges: u8 = 0
var inb: u8 = 0
scene A {
  every frame {
    if held.a { down +%= 1 }
    if pressed.a { edges +%= 1 }
  }
  loop { yield }
}
scene B {
  every frame { if held.a { inb +%= 1 } }
  loop { yield }
}
start A
test H \"held across a cycle in B\" in B {
  hold a until inb >= 2 within 5
  power_cycle
  tick 3
  expect down == 3 && edges == 1 && inb == 0
  release a
  tick 2
  expect down == 3 && edges == 1
}
";

#[test]
fn a_button_held_through_a_power_cycle_in_another_scene_agrees() {
    let Some(v) = both("held", OTHER_HELD) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let t = &v["result"]["tests"][0];
    assert_eq!(t["interp_status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}

#[test]
fn a_power_cycle_in_another_scene_keeps_the_battery() {
    let Some(v) = both("kept", OTHER_KEPT) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(v["result"]["tests"][0]["rom"]["status"], "pass", "{v}");
}

/// The same pixel art test_on_rom_parts.rs draws.
fn art(dir: &Path) {
    let head =
        "format gbcli-pixels 1\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\n";
    let mut lead = String::new();
    let mut hat = String::new();
    for who in 0..2 {
        for y in 0..32 {
            for frame in 0..2 {
                let row = match (who, frame, y % 4) {
                    (0, _, 0) => "3......3333.....",
                    (0, 0, _) => "1.2.3.1.1.2.3.1.",
                    (0, _, _) => "11..22..33..11..",
                    (_, _, 0) => "2222....3333....",
                    (_, 0, _) => "12121212.3.3.3.3",
                    _ => "3.2.1.3.2.1.3.2.",
                };
                lead.push_str(row);
            }
            hat.push_str(if y < 3 {
                "2233223322332233"
            } else {
                "................"
            });
            hat.push_str("................");
            lead.push('\n');
            hat.push('\n');
        }
    }
    std::fs::write(
        dir.join("lead.pixels"),
        format!("{head}size 32 64\nrows 0 0\n{lead}"),
    )
    .unwrap();
    std::fs::write(
        dir.join("hat.pixels"),
        format!("{head}size 32 64\nrows 0 0\n{hat}"),
    )
    .unwrap();
}

/// `ldh test --on both --json` on `source`: each test's status, ROM status
/// and ROM message.
fn on_both(name: &str, source: &str) -> Option<Vec<(String, String, String)>> {
    let bin = gbcli()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv190-{name}-cli"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    art(&dir);
    std::fs::write(dir.join("p.ldh"), source).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "test",
            dir.join("p.ldh").to_str().unwrap(),
            "--on",
            "both",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("{e}: {text} {}", String::from_utf8_lossy(&out.stderr)));
    let tests = v["result"]["tests"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"));
    Some(
        tests
            .iter()
            .map(|t| {
                (
                    t["status"].as_str().unwrap_or("").to_owned(),
                    t["rom"]["status"].as_str().unwrap_or("").to_owned(),
                    t["rom"]["message"].to_string(),
                )
            })
            .collect(),
    )
}

/// A part set in a scene with no actor of the sprite, a change across
/// `goto`, then a cycle: parts compared every tick.
const SCENES: &str = "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
scene Quiet {
  wait 1
  lead.hat = .bare
  wait 2
  goto Loud
}
scene Loud {
  spawn Singer(pos: (16, 24))
  wait 1
  lead.who = .b
  loop { yield }
}
start Quiet
test Q \"parts across scenes\" {
  tick 3
  expect lead.hat == .bare
  tick 12
  expect lead.who == .b && lead.hat == .bare
  power_cycle
  expect lead.who == .a && lead.hat == .cap
  tick 1
  expect lead.who == .a && lead.hat == .cap
  tick 20
  expect lead.who == .b && lead.hat == .bare
}
";

#[test]
fn parts_across_scenes_and_a_power_cycle_agree() {
    let Some(r) = on_both("scenes", SCENES) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(r[0], ("pass".into(), "pass".into(), "null".into()), "{r:?}");
}

/// A test's own write of a part: the record's variant changes with no poke
/// able to carry it, so the ROM side must skip the test, never pass it.
const WRITES_A_PART: &str = "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
scene S {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
test W \"a test sets a part\" {
  tick 2
  set lead.who = .b
  tick 4
  expect lead.who == .b
}
";

#[test]
fn a_tests_own_write_of_a_part_is_never_a_rom_pass() {
    let Some(r) = on_both("write", WRITES_A_PART) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(r[0].1, "skipped", "{r:?}");
}
