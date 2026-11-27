//! `ldh measure` (07 ▸ Verbs, the Act row; leaf IWNaTi): the game built as
//! `ldh build` builds it and run in gbcli under a key script, each tick's
//! cycles measured, and the worst tick per scene reported against the
//! frame, scene-change ticks exempt (06 ▸ Budgets), an overrun a warning
//! (rulings ▸ Twelfth round 25). The cases that run need gbcli:
//! `LDH_GBCLI`, else a sibling checkout's debug build; without one they say
//! so and pass. Cycle counts are gbcli's, which are deterministic, so they
//! are pinned exactly.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh::measure::overrun_warnings;
use ldh_gbcli::measure::{TickCost, report};

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ldh(gbcli: Option<&Path>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.args(args).current_dir(repo());
    if let Some(g) = gbcli {
        cmd.env("LDH_GBCLI", g);
    }
    cmd.output().expect("the ldh binary runs")
}

fn text(o: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// r19-scenes runs scene A until Select, then B until Start: each `goto`
/// tick is exempt and listed, and each scene has a worst tick.
const KEYS: &str = "SELECT@10 -SELECT@11 START@20 -START@21";

#[test]
fn measure_reports_the_worst_tick_per_scene_of_a_built_rom() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let o = ldh(
        Some(&bin),
        &[
            "measure",
            "fixtures/programs/r19-scenes.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            KEYS,
            "--json",
        ],
    );
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["ok"], true, "{out}");
    let r = &v["result"];
    assert_eq!(r["target"], "dmg");
    assert_eq!(r["logic_ticks"], 30);
    assert_eq!(r["frame_m"], 17_556);
    let scenes = r["scenes"].as_array().unwrap();
    assert_eq!(scenes.len(), 2, "{out}");
    assert_eq!(scenes[0]["scene"], "A");
    assert_eq!(scenes[1]["scene"], "B");
    // A runs ticks 0-9 and 21-29, B ticks 11-19; ticks 10 and 20 apply a
    // goto and are exempt.
    assert_eq!(scenes[0]["ticks"], 19, "{out}");
    assert_eq!(scenes[1]["ticks"], 9, "{out}");
    assert_eq!(scenes[0]["changes"][0]["tick"], 10, "{out}");
    assert_eq!(scenes[0]["changes"][0]["to"], "B", "{out}");
    assert_eq!(scenes[1]["changes"][0]["tick"], 20, "{out}");
    assert_eq!(scenes[1]["changes"][0]["to"], "A", "{out}");
    assert_eq!(
        scenes[0]["worst"],
        serde_json::json!({"tick": 0, "m": 747, "per_mille": 43}),
        "{out}"
    );
    assert_eq!(
        scenes[1]["worst"],
        serde_json::json!({"tick": 11, "m": 600, "per_mille": 34}),
        "{out}"
    );
    for s in scenes {
        assert_eq!(s["overran"], 0, "{out}");
    }
    assert_eq!(v["warnings"], serde_json::json!([]), "{out}");
}

/// The text form: one line per scene, then the exempt ticks; pinned, since
/// gbcli's counts are deterministic.
#[test]
fn measure_prints_one_line_per_scene() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let o = ldh(
        Some(&bin),
        &[
            "measure",
            "fixtures/programs/r19-scenes.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            KEYS,
        ],
    );
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}{err}");
    // Tick 0 is A's worst: the scene script's three spawns run in it.
    // Leaf Y0tol5's jumps (ldh-gb jumps.rs) took 2 M and 1 M off the
    // scene changes (1,235 and 1,165 before).
    assert_eq!(
        out,
        "measured fixtures/programs/r19-scenes.ldh on dmg: 30 logic ticks, frame 17,556 M-cycles
scene A: worst tick 0, 747 M-cycles (4.3%), of 19 ticks
  scene change at tick 10 to B: 1,233 M-cycles (7.0%), exempt
scene B: worst tick 11, 600 M-cycles (3.4%), of 9 ticks
  scene change at tick 20 to A: 1,164 M-cycles (6.6%), exempt
"
    );
    assert!(err.is_empty(), "{err}");
}

/// Every order program `ldh build` makes is measured: a ROM, a worst tick
/// in each scene it enters, none over the frame.
#[test]
#[ignore = "pre-release: builds and runs all 17 order programs in gbcli"]
fn prerelease_measure_runs_every_order_program() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    const ORDER: [&str; 17] = [
        "das",
        "event",
        "r13-for",
        "r13-wait",
        "r13-walk",
        "r19-freeze",
        "r19-hit",
        "r19-kill",
        "r19-m",
        "r19-nest",
        "r19-owner",
        "r19-press",
        "r19-scenes",
        "r19-self",
        "r19-start",
        "r19-susp",
        "r19-vec",
    ];
    for name in ORDER {
        let file = format!("fixtures/programs/{name}.ldh");
        let o = ldh(
            Some(&bin),
            &[
                "measure",
                &file,
                "--logic-ticks",
                "60",
                "--keys",
                "A@5 -A@6 B@10 -B@11 SELECT@20 -SELECT@21 START@30 -START@31",
                "--json",
            ],
        );
        let (out, err) = text(&o);
        assert_eq!(o.status.code(), Some(0), "{name}: {out}{err}");
        let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        let scenes = v["result"]["scenes"].as_array().unwrap();
        assert!(!scenes.is_empty(), "{name}: {out}");
        for s in scenes {
            if s["ticks"].as_u64().unwrap() > 0 {
                let m = s["worst"]["m"].as_u64().unwrap();
                assert!(m > 0 && m < 17_556, "{name}: {out}");
            }
        }
        eprintln!("{name}: {}", v["result"]["scenes"]);
    }
}

#[test]
fn measure_refuses_an_unknown_flag() {
    let o = ldh(
        None,
        &["measure", "fixtures/programs/r19-scenes.ldh", "--bogus"],
    );
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}{err}");
    assert!(err.starts_with("ldh: bad_request: "), "{err}");
}

/// `--scene S` is 07's and is not built: it says so rather than reading as
/// unknown.
#[test]
fn measure_scene_is_not_built_yet() {
    let o = ldh(
        None,
        &[
            "measure",
            "fixtures/programs/r19-scenes.ldh",
            "--scene",
            "A",
        ],
    );
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}{err}");
    assert!(err.starts_with("ldh: not_built: "), "{err}");
}

#[test]
fn measure_of_a_game_with_errors_is_check_failed() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-measure-bad");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("bad.ldh"),
        "game G { target: dmg }\nvar x: u8 = nosuch\n",
    )
    .unwrap();
    let file = dir.join("bad.ldh").display().to_string();
    let o = ldh(None, &["measure", &file]);
    let (out, err) = text(&o);
    assert_eq!(o.status.code(), Some(4), "{out}{err}");
    assert!(err.starts_with("ldh: check_failed: "), "{err}");
}

/// The overrun warning (W-TICK-OVERRAN, 08's wording) is one per scene, on
/// its worst tick, at the scene's declaration; an exempt tick never warns.
#[test]
fn an_overrun_is_one_warning_per_scene_at_its_declaration() {
    let parse = ldh_syntax::check(
        "game.ldh",
        "game G { target: dmg }\n\nscene Level {\n  loop { yield }\n}\n\nscene Over {\n  loop { yield }\n}\n\nstart Level\n",
    );
    let names = vec!["Level".to_owned(), "Over".to_owned()];
    let t = |tick, scene, next, m| TickCost {
        tick,
        scene: Some(scene),
        next: Some(next),
        scene_started: scene != next,
        display_off: None,
        cut_wait: 0,
        m,
    };
    let costs = [
        t(0, 0, 0, 18_000),
        t(1, 0, 0, 18_940),
        t(2, 0, 1, 40_000),
        t(3, 1, 1, 1_000),
    ];
    let r = report(&costs, &names, 17_556);
    let w = overrun_warnings(&r, std::slice::from_ref(&parse));
    assert_eq!(w.len(), 1);
    let d = &w[0];
    assert_eq!(d.code, ldh_diag::Code::TickOverran);
    assert_eq!(
        d.message,
        "ldh measure: scene Level, tick 1 took 18,940 M-cycles, over the frame (17,556); the previous frame showed twice"
    );
    assert_eq!(
        (d.primary.file.as_str(), d.primary.line, d.primary.col),
        ("game.ldh", 3, 7)
    );
}
