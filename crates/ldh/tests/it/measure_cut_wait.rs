//! Rulings ▸ Hundred-fourth round 2 (leaf dSu4RZ; 06 ▸ Budgets, Revision
//! 615): a `cut`'s between-ticks wait, its body and the camera streamer's
//! catch-up run with the LCD off between two ticks (patterns.md Errata
//! 84), is exempt from the budget, as a display-off tick is. `ldh measure`
//! takes it out of the tick whose run carries it (the tick after the one
//! that armed the cut), gates that tick on its own cycles, and lists the
//! wait apart under its scene. The cases that run need gbcli: `LDH_GBCLI`,
//! else a sibling checkout's debug build; without one they say so and
//! pass.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gbcli::measure::{TickCost, report};

const FRAME_M: u64 = 17_556;

fn t(tick: u32, m: u64, cut_wait: u64) -> TickCost {
    TickCost {
        tick,
        scene: Some(0),
        next: Some(0),
        scene_started: false,
        display_off: Some(false),
        m,
        cut_wait,
    }
}

#[test]
fn a_cut_wait_is_listed_apart_and_its_tick_gated_on_its_own_cycles() {
    let costs = [t(0, 9_000, 0), t(1, 5_000, 66_663), t(2, 8_000, 0)];
    let r = report(&costs, &["Level".to_owned()], FRAME_M);
    let level = &r.scenes[0];
    assert_eq!(level.ticks, 3, "the tick after the wait is still gated");
    assert_eq!(level.worst.map(|w| (w.tick, w.m)), Some((0, 9_000)));
    assert_eq!(level.overran, 0, "the wait is never an overrun");
    assert_eq!(
        level
            .cut_waits
            .iter()
            .map(|f| (f.tick, f.m, f.per_mille))
            .collect::<Vec<_>>(),
        [(1, 66_663, 3797)]
    );
    assert!(level.display_off.is_empty() && level.changes.is_empty());
    assert!(r.overruns().is_empty());
}

/// A wait whose body went to another scene runs in the old scene's run,
/// before the new scene's first tick with the display off: the wait is
/// listed under the scene the run began in, and the rest of the run as
/// that scene's change.
#[test]
fn a_cut_wait_before_a_scene_change_is_listed_under_the_old_scene() {
    let costs = [
        t(0, 900, 0),
        TickCost {
            tick: 1,
            scene: Some(0),
            next: Some(1),
            scene_started: true,
            display_off: Some(true),
            m: 12_000,
            cut_wait: 30_000,
        },
        TickCost {
            scene: Some(1),
            next: Some(1),
            ..t(2, 700, 0)
        },
    ];
    let r = report(&costs, &["A".to_owned(), "B".to_owned()], FRAME_M);
    let (a, b) = (&r.scenes[0], &r.scenes[1]);
    assert_eq!(
        a.cut_waits
            .iter()
            .map(|f| (f.tick, f.m))
            .collect::<Vec<_>>(),
        [(1, 30_000)]
    );
    assert_eq!(
        a.changes.iter().map(|c| (c.tick, c.m)).collect::<Vec<_>>(),
        [(1, 12_000)]
    );
    assert!(b.cut_waits.is_empty());
    assert_eq!(b.worst.map(|w| w.tick), Some(2));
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

/// A cut armed in tick 4 whose body runs 2,000 additions, several frames'
/// work with the LCD off, then nothing costly.
const CUT_WAIT: &str = "game CutWait { target: dmg, edition: 1 }
var n: u16 = 0
var k: u8 = 0
scene S {
  text \"HI\" at (1, 1)
  every frame { k += 1 }
  wait 4
  cut {
    repeat 200 {
      repeat 10 { n += 1 }
    }
  }
  wait 99
}
start S
";

fn program(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cut-wait-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cut_wait.ldh");
    std::fs::write(&path, CUT_WAIT).unwrap();
    path
}

fn measure(bin: &Path, path: &Path, json: bool) -> (Option<i32>, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.arg("measure").arg(path).args(["--logic-ticks", "8"]);
    if json {
        cmd.arg("--json");
    }
    let o = cmd.env("LDH_GBCLI", bin).output().unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// On the built ROM, the wait (over the frame) is listed apart, before
/// tick 5, the tick after the one that armed it; tick 5 is gated on its
/// own cycles, under the frame, and no W-TICK-OVERRAN is given.
#[test]
fn measure_lists_a_cut_wait_apart_and_gives_no_overrun_for_it() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, out, err) = measure(&bin, &program("json"), true);
    assert_eq!(code, Some(0), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let s = &v["result"]["scenes"][0];
    assert_eq!(s["scene"], "S", "{out}");
    let waits = s["cut_waits"].as_array().expect("cut_waits");
    assert_eq!(waits.len(), 1, "{out}");
    assert_eq!(waits[0]["tick"], 5, "{out}");
    assert!(waits[0]["m"].as_u64().unwrap() > FRAME_M, "{out}");
    // Tick 0 runs with the display off; the other seven are gated.
    assert_eq!(s["ticks"], 7, "{out}");
    assert!(s["worst"]["m"].as_u64().unwrap() < FRAME_M, "{out}");
    assert_eq!(s["overran"], 0, "{out}");
    assert_eq!(v["warnings"], serde_json::json!([]), "{out}");
}

/// The text form lists the wait under its scene, beside the display-off
/// tick, in tick order.
#[test]
fn measure_prints_a_cut_wait_under_its_scene() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, out, err) = measure(&bin, &program("text"), false);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(!err.contains("W-TICK-OVERRAN"), "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[1].starts_with("scene S: worst tick "), "{out}");
    assert!(!lines[1].contains("over the frame"), "{out}");
    assert!(lines[2].starts_with("  display-off tick 0: "), "{out}");
    assert!(
        lines[3].starts_with("  cut's wait before tick 5: ") && lines[3].ends_with(", exempt"),
        "{out}"
    );
    assert_eq!(lines.len(), 4, "{out}");
}

/// The profiled run of the tick after a cut holds the cut's wait, so that
/// tick's rows add up to both, as `ldh measure`'s page says.
#[test]
fn the_profile_after_a_cut_adds_up_to_the_tick_and_its_wait() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("measure")
        .arg(program("profile"))
        .args([
            "--logic-ticks",
            "8",
            "--profile",
            "5",
            "--top",
            "1000",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let rows = v["result"]["profile"]["routines"].as_array().unwrap();
    let own: u64 = rows
        .iter()
        .map(|r| r["exclusive_m"].as_u64().unwrap())
        .sum();
    let wait = v["result"]["scenes"][0]["cut_waits"][0]["m"]
        .as_u64()
        .unwrap();
    let worst = v["result"]["scenes"][0]["worst"]["m"].as_u64().unwrap();
    // Tick 5 is gated, so its own cycles are no more than the worst tick's.
    assert!(
        own > wait && own - wait <= worst,
        "{own} {wait} {worst}\n{out}"
    );
}
