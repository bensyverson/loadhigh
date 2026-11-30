//! `ldh measure`'s top routines (leaf BMbKFl): W-TICK-OVERRAN says to see
//! the tick's top statements in the report, so the report of a scene that
//! overran lists, for its worst tick, the routines that cost the most,
//! each as the file, line and name of the declaration the linker's map
//! says its code was lowered from, with its M-cycles.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gbcli::measure::Sections;

const MAP: &str = r#"SUMMARY:
	ROM0: 1 section
ROM0 bank #0:
	SECTION: $0000 ($0000 bytes) ["game.ldh:12:S dispatch"]
	SECTION: $0150-$02c7 ($0178 bytes) ["runtime.asm:584:phase 1"]
ROMX bank #1:
	SECTION: $4000-$454e ($054f bytes) ["/work/game.ldh:11:S.main"]
	SECTION: $454f-$4629 ($00db bytes) ["/work/game.ldh:5:advance"]
ROMX bank #2:
	SECTION: $4000-$40ff ($0100 bytes) ["/work/game.ldh:30:the: boss"]
"#;

#[test]
fn a_maps_sections_name_the_source_of_each_address() {
    let s = Sections::parse(MAP);
    let at = |bank, addr| {
        s.locate(bank, addr)
            .map(|x| (x.file.as_str(), x.line, x.what.as_str()))
    };
    assert_eq!(at(1, 0x4550), Some(("/work/game.ldh", 5, "advance")));
    assert_eq!(at(1, 0x4000), Some(("/work/game.ldh", 11, "S.main")));
    // The same address in another bank is another section.
    assert_eq!(at(2, 0x4001), Some(("/work/game.ldh", 30, "the: boss")));
    // An address below the window is bank 0's, whatever bank was mapped.
    assert_eq!(at(2, 0x0200), Some(("runtime.asm", 584, "phase 1")));
    // Past every section, or in an empty one: none.
    assert_eq!(at(1, 0x5000), None);
    assert_eq!(at(0, 0x0000), None);
}

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// A scene whose tick spends most of its time in one proc: 40 loops of
/// 40 additions, over the frame's 17,556 M-cycles.
const BUSY: &str = "game Busy { target: dmg, edition: 1 }
var c: u16 = 0
proc grind(n: u8) {
  var i: u8 = 0
  while i < n max 64 {
    c +%= 7
    i += 1
  }
}
scene Work {
  every frame {
    repeat 40 { grind(40) }
  }
  loop { yield }
}
start Work
";

fn run(name: &str, args: &[&str]) -> Option<(String, String, Option<i32>)> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("measure-top-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("game.ldh"), BUSY).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("measure")
        .arg(dir.join("game.ldh"))
        // The proc is a routine of its own only before ldh-opt inlines it.
        .args(["--logic-ticks", "6", "--passes", "none"])
        .args(args)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    Some((
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code(),
    ))
}

#[test]
fn an_overrun_scene_lists_the_routines_of_its_worst_tick() {
    let Some((out, err, code)) = run("text", &[]) else {
        return;
    };
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("over the frame"), "the tick overran: {out}");
    assert!(
        out.contains("top routines in scene Work, tick "),
        "the breakdown the warning promises: {out}"
    );
    assert!(
        out.contains("game.ldh:3 grind"),
        "names the proc by line: {out}"
    );
}

/// A routine the machine enters without a call (start-up, a vector, a
/// jump) has no caller to bound its "with callees" figure: the profiler
/// counts that path's cycles whatever the tick, so the line shows a dash
/// rather than a total larger than the tick (leaf NxeLAC item 8/12).
#[test]
fn a_routine_no_call_enters_shows_no_inclusive_total() {
    let Some((out, err, code)) = run("root", &[]) else {
        return;
    };
    assert_eq!(code, Some(0), "{out}{err}");
    let line = out
        .lines()
        .find(|l| l.contains("start-up (0 calls)"))
        .unwrap_or_else(|| panic!("no start-up line in: {out}"));
    let cols: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(cols[1], "–", "the inclusive column of a root: {line}");
    assert!(
        !line.contains("70,"),
        "a root's inclusive must not print as a number: {line}"
    );
}

/// Leaf NxeLAC: `--profile T` names any tick's costliest routines, in the
/// frame or over it, where the overrun report could only profile the worst
/// tick of a scene that overran.
#[test]
fn a_profile_of_one_tick_lists_its_routines_without_an_overrun() {
    let Some((out, err, code)) = run("one", &["--profile", "1", "--top", "3"]) else {
        return;
    };
    assert_eq!(code, Some(0), "{out}{err}");
    let at = out
        .lines()
        .position(|l| l.contains("profile of tick 1"))
        .unwrap_or_else(|| panic!("no profile section in: {out}"));
    let rows: Vec<&str> = out
        .lines()
        .skip(at + 1)
        .filter(|l| !l.trim().is_empty())
        .collect();
    assert!(
        !rows.is_empty() && rows.len() <= 3,
        "--top 3 lists at most three rows: {rows:?}"
    );
    assert!(out.contains("game.ldh:3 grind"), "{out}");
}

#[test]
fn json_carries_a_profiled_tick_beside_the_overruns() {
    let Some((out, err, code)) = run("profile-json", &["--profile", "1", "--top", "2", "--json"])
    else {
        return;
    };
    assert_eq!(code, Some(0), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let p = &v["result"]["profile"];
    assert_eq!(p["tick"], 1, "{out}");
    let rows = p["routines"].as_array().expect("routines");
    assert!(!rows.is_empty() && rows.len() <= 2, "{out}");
}

#[test]
fn a_profile_past_the_measured_ticks_is_refused() {
    let Some((out, err, code)) = run("past", &["--profile", "6"]) else {
        return;
    };
    assert_ne!(code, Some(0), "{out}{err}");
    assert!(err.contains("past the 6 logic ticks"), "{err}");
}

#[test]
fn json_carries_the_same_routines_sorted_by_exclusive_cycles() {
    let Some((out, err, code)) = run("json", &["--json"]) else {
        return;
    };
    assert_eq!(code, Some(0), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let top = &v["result"]["top"][0];
    assert_eq!(top["scene"], "Work", "{out}");
    let rows = top["routines"].as_array().expect("routines");
    assert!(!rows.is_empty() && rows.len() <= 8, "{out}");
    assert!(
        rows.iter()
            .any(|r| r["source"]["what"] == "grind" && r["source"]["line"] == 3),
        "{out}"
    );
    // Sorted by exclusive cycles, most first.
    let m: Vec<u64> = rows
        .iter()
        .map(|r| r["exclusive_m"].as_u64().unwrap())
        .collect();
    assert!(m.windows(2).all(|w| w[0] >= w[1]), "{m:?}");
}

/// The overrun scene's worst tick, its figure and every routine's row.
fn worst_tick_rows(name: &str) -> Option<(u64, Vec<serde_json::Value>)> {
    let (out, err, code) = run(name, &["--top", "1000", "--json"])?;
    assert_eq!(code, Some(0), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let worst = v["result"]["scenes"][0]["worst"]["m"].as_u64().unwrap();
    let rows = v["result"]["top"][0]["routines"]
        .as_array()
        .unwrap()
        .clone();
    Some((worst, rows))
}

/// A tick's cost leaves halted cycles out, so each routine's own figure
/// does too (issue cuQ3Cv): they add up to the tick, and the list stays
/// sorted by them.
#[test]
fn own_figures_add_up_to_the_ticks_cost() {
    let Some((worst, rows)) = worst_tick_rows("own-sum") else {
        return;
    };
    let own: Vec<u64> = rows
        .iter()
        .map(|r| r["exclusive_m"].as_u64().unwrap())
        .collect();
    assert_eq!(own.iter().sum::<u64>(), worst, "{rows:?}");
    assert!(own.windows(2).all(|w| w[0] >= w[1]), "{own:?}");
}

/// A routine no call enters has no with-callees figure in the JSON either:
/// the profiler's is the whole run, its halts included.
#[test]
fn json_gives_no_inclusive_total_for_a_routine_no_call_enters() {
    let Some((worst, rows)) = worst_tick_rows("root-json") else {
        return;
    };
    let (roots, called): (Vec<_>, Vec<_>) = rows.iter().partition(|r| r["calls"] == 0);
    assert!(!roots.is_empty() && !called.is_empty(), "{rows:?}");
    for r in roots {
        assert!(r.get("inclusive_m").is_none(), "{r}");
    }
    for r in called {
        assert!(r["inclusive_m"].as_u64().unwrap() <= worst, "{r}");
    }
}
