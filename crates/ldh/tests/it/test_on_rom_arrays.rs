//! Rulings ▸ Hundred-eighteenth round 1 (question 925 (a)): a test that
//! reads or writes an array's element runs on the ROM, the elements in the
//! record on both sides and compared every tick, a write reaching the ROM
//! as pokes (it was skipped as "an element of var log, which the trace
//! does not carry"); a ROM whose element differs diverges at the
//! element's path though no `expect` reads it; and `ldh trace`, which
//! reads no layout, records no element.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const SOURCE: &str = "game A { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 0 }
record Part { steps: Step[2], resting: bool = false }
var log: u8[4]
var parts: Part[3]
var at: u8 = 0
actor Hero 8x8 {
  bag: u8[2] = [5, 6]
  every frame { bag[1] +%= 1 }
}
scene S {
  grid: i8[2] = [0, 0]
  spawn Hero(pos: (8, 8))
  every frame {
    log[at & 3] +%= 3
    parts[at % 3].steps[1].note +%= at
    parts[2].resting = !parts[2].resting
    grid[1] -%= 1
    at +%= 1
  }
  loop { yield }
}
start S
test Read \"the elements read on both\" {
  tick 6
  expect log[1] == 6 && parts[2].steps[1].note == 7 && S.grid[1] == -6 && Hero.bag[1] == 11
}
test Write \"a test's element writes reach the ROM\" {
  tick 2
  set log[3] = 40
  set parts[1].resting = true
  set Hero.bag[0] = 9
  tick 2
  expect log[3] == 43 && parts[1].resting && Hero.bag[0] == 9
}
";

fn game_of(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("test-on-rom-arrays")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.ldh"), source).unwrap();
    dir.join("a.ldh")
}

fn ldh(bin: &Path, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim())
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code(), v)
}

#[test]
fn tests_reading_and_writing_elements_pass_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = game_of("both", SOURCE);
    let (code, v) = ldh(
        &bin,
        &["test", path.to_str().unwrap(), "--on", "both", "--json"],
    );
    assert_eq!(code, Some(0), "{v}");
    for (i, name) in ["Read", "Write"].iter().enumerate() {
        let t = &v["result"]["tests"][i];
        assert_eq!(t["name"], *name, "{v}");
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

/// A ROM built from a mutant whose `log` steps by 2 at element 0 diverges
/// from the interpreter running the original at `vars.log[0]` at the
/// first tick it differs, though `Read`'s `expect` reads only element 1:
/// every element is compared every tick.
#[test]
fn a_rom_whose_element_differs_diverges_at_the_elements_path() {
    // The library's build finds gbcli by LDH_GBCLI alone (ldh::build::gbcli).
    if std::env::var_os("LDH_GBCLI").is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let original = game_of("diverges", SOURCE);
    let mutant = original.with_file_name("m.ldh");
    let from = "    log[at & 3] +%= 3\n";
    let to = "    log[at & 3] +%= 3\n    if at == 0 { log[0] -%= 1 }\n";
    let changed = SOURCE.replace(from, to);
    assert_ne!(changed, SOURCE);
    std::fs::write(&mutant, changed).unwrap();
    let (mpath, opath) = (mutant.to_str().unwrap(), original.to_str().unwrap());
    let mgame = ldh::game::load(mpath, None).unwrap();
    let mchecked = ldh::game::check(mpath, &mgame).unwrap();
    let mut rom = ldh::test_rom::build_for_tests(mpath, &mgame, &mchecked).unwrap();
    let game = ldh::game::load(opath, None).unwrap();
    let checked = ldh::game::check(opath, &game).unwrap();
    let options = ldh_interp::TestOptions {
        only: Some("Read".into()),
        step_budget: ldh_interp::STEPS_PER_TICK,
    };
    let companion = rom.companion().expect("the mutant builds");
    let run = ldh_interp::run_tests_on(
        &checked,
        &options,
        &mut || ldh_interp::Control::Go,
        Some(companion as &mut dyn ldh_interp::Companion),
    )
    .unwrap();
    let r = &run.reports[0];
    assert_eq!(r.outcome, ldh_interp::TestOutcome::Passed);
    match &r.rom {
        Some(ldh_interp::RomOutcome::Diverged {
            tick,
            path,
            interpreter,
            rom,
        }) => {
            assert_eq!((*tick, path.as_str()), (1, "vars.log[0]"));
            assert_eq!((interpreter.as_str(), rom.as_str()), ("3", "2"));
        }
        other => panic!("{other:?}"),
    }
}

/// `ldh trace` reads no layout, so its records carry no element: a trace
/// keeps its bytes whatever arrays the program holds.
#[test]
fn ldh_trace_records_no_element() {
    let path = game_of("trace", SOURCE);
    let (code, v) = ldh(
        Path::new("/nonexistent/gbcli"),
        &[
            "trace",
            path.to_str().unwrap(),
            "--logic-ticks",
            "3",
            "--json",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    let records = v["result"]["records"].to_string();
    assert!(records.contains("\"at\":"), "{records}");
    for element in ["log[", "parts[", "grid[", "bag["] {
        assert!(!records.contains(element), "{element} in {records}");
    }
}
