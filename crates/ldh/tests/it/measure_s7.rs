//! Criterion RrH of leaf IWNaTi: ldh-gbcli's measurement, run on spike
//! S7's own hand-lowered ROMs (`fixtures/roms/s7/plat`, `soko`) under S7's
//! own key scripts and pokes (S7's retired `s7.py`), against S7's recorded
//! figures (project/2026-11-07-spike-s7-kernels.md, and the finding
//! project/2026-11-15-ldh-measure-against-s7.md, which explains the gap to
//! S7's whole-tick sum). Pre-release: each case builds a ROM and runs 600
//! ticks through the debug gbcli. Needs gbcli and RGBDS; without gbcli it
//! says so and passes.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{BuildArgs, WriteArg, WriteKind, parse_keys};
use ldh_gbcli::Serve;
use ldh_gbcli::measure::{Counter, Probe, SceneByte, Script, measure_ticks, report};
use ldh_ir::Input;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// S7's two ROMs and every file they include, flattened into one folder.
fn sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/roms/s7")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// Builds S7's `rom` from a copy of its sources (gbcli writes
/// its objects under the project, so the repo's tree is left alone), and
/// starts a session on it. Each scenario (`case`, gbcli's `[a-z0-9-]`) has
/// a folder and a session of its own, so the tests run in parallel.
fn start(bin: &Path, rom: &str, case: &str) -> (Serve, PathBuf) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("measure-s7")
        .join(case);
    let _ = fs::remove_dir_all(&root);
    copy_dir(&sources().join("include"), &root.join("s7/include"));
    copy_dir(&sources().join(rom), &root.join("s7/rom").join(rom));
    fs::create_dir_all(root.join(".gbcli")).unwrap();
    let out = root.join(format!("{rom}.gb"));
    let mut serve = Serve::start(bin, &root, None).unwrap();
    serve
        .build(BuildArgs {
            dir: Some(root.join("s7").display().to_string()),
            src: vec![format!("rom/{rom}")],
            include: vec!["include".to_owned()],
            out: Some(out.display().to_string()),
            ..BuildArgs::default()
        })
        .unwrap();
    drop(serve);
    let serve = Serve::start(bin, &root, Some((case, &out))).unwrap();
    (serve, out)
}

fn symbol(rom: &Path, name: &str) -> u16 {
    let text = fs::read_to_string(rom.with_extension("sym")).unwrap();
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(_, n)| *n == name)
        .map(|(a, _)| u16::from_str_radix(a.split_once(':').unwrap().1, 16).unwrap())
        .unwrap_or_else(|| panic!("no {name} in the .sym"))
}

/// `$D012=$00,$48,$00` or `wLives=$63`, as s7.py writes a poke.
fn poke(text: &str) -> WriteArg {
    let (target, bytes) = text.split_once('=').unwrap();
    WriteArg {
        kind: WriteKind::Poke,
        target: target.to_owned(),
        bytes: bytes
            .split(',')
            .map(|b| u8::from_str_radix(b.trim_start_matches('$'), 16).unwrap())
            .collect(),
    }
}

/// S7's scenario on its ROM, as s7.py sets it up: booted to tick 8, the
/// pokes written, then `ticks` ticks under the keys. S7's `@N` is a gbcli
/// frame offset from that stop, which falls just before a vblank, so `@1`
/// is the vblank the first tick follows: logic tick 0 here, and `@N` is
/// tick N − 1 (S7 runs one tick a frame and lags none). The worst gated
/// tick of the scene Level.
struct Scenario<'a> {
    rom: &'a str,
    case: &'a str,
    scenes: &'a [&'a str],
    keys: &'a str,
    pokes: &'a [&'a str],
    ticks: u32,
}

fn worst(bin: &Path, s: &Scenario) -> u64 {
    let Scenario {
        rom,
        case,
        scenes,
        keys,
        pokes,
        ticks,
    } = *s;
    let (mut serve, out) = start(bin, rom, case);
    let probe = Probe {
        ready: Some(format!("u16[${:04X}] == 8", symbol(&out, "wTicks"))),
        counter: Counter::U16(symbol(&out, "wTicks")),
        scene: Some(SceneByte {
            at: symbol(&out, "wScene"),
            names: scenes.iter().map(|s| (*s).to_owned()).collect(),
        }),
        scene_starts: None,
        tick_off: None,
        cut: None,
    };
    let mut events = parse_keys(keys).unwrap();
    for e in &mut events {
        e.at = e.at.saturating_sub(1);
    }
    let input = Input {
        ticks,
        keys: ldh_interp::key_changes(&events, ticks).changes,
        pokes: Vec::new(),
    };
    let script = Script {
        ticks,
        keys: ldh_oracle::gbcli::key_events(&input),
        pokes: vec![(0, pokes.iter().map(|p| poke(p)).collect())],
    };
    let costs = measure_ticks(&mut serve, &probe, &script).unwrap();
    let r = report(&costs, &probe.scene.unwrap().names, 17_556);
    let level = &r.scenes[0];
    assert_eq!(level.scene, "Level");
    assert!(level.changes.is_empty(), "{r:?}");
    let w = level.worst.unwrap();
    eprintln!(
        "{rom}: worst tick {} at {} M ({} ticks)",
        w.tick, w.m, level.ticks
    );
    w.m
}

/// The measured worst tick against S7's figures: exactly S7's own
/// driver's busiest `--frame-budget` frame as last pinned (the
/// finding's table, from `scripts/s7_reference.py`, retired with S7's
/// `s7.py` on 2026-11-20, so a change to these ROMs or to gbcli's timing
/// means re-pinning by hand from this test's own report), and no more
/// than S7's recorded whole tick, the sum of two maxima, and within
/// `slack` of it (the finding explains the gap).
fn agrees(got: u64, busiest_today: u64, whole_tick: u64, slack: f64, what: &str) {
    assert_eq!(got, busiest_today, "{what}: against S7's busiest frame");
    let under = (whole_tick - got.min(whole_tick)) as f64 / whole_tick as f64;
    assert!(
        got <= whole_tick && under <= slack,
        "{what}: measured {got} M against S7's whole tick {whole_tick} M ({:.2}% under)",
        under * 100.0
    );
}

const HERO_AT_72: &str = "$D012=$00,$48,$00";
const LIVES_99: &str = "wLives=$63";
const RUN_JUMP: &str = "RIGHT@1 A@10 -A@40 A@60 -A@90 -RIGHT@120 LEFT@121 A@140 -A@170 \
    A@200 -A@230 -LEFT@260 RIGHT@261 A@280 -A@310 A@330 -A@360 -RIGHT@400 LEFT@401 A@420 \
    -A@450 A@480 -A@510 -LEFT@599";
const SOKO_RUN: &str = "UP@10 -UP@12 UP@30 -UP@32 UP@50 -UP@52 LEFT@70 -LEFT@72 LEFT@90 \
    -LEFT@92 LEFT@110 -LEFT@112 DOWN@130 -DOWN@132 B@150 -B@152 B@170 -B@172 B@190 -B@192 \
    RIGHT@210 -RIGHT@212 DOWN@230 -DOWN@232 DOWN@250 -DOWN@252 LEFT@270 -LEFT@272 LEFT@290 \
    -LEFT@292 LEFT@310 -LEFT@312 LEFT@330 -LEFT@332 UP@350 -UP@352 B@370 -B@372 B@390 \
    -B@392 B@410 -B@412 RIGHT@450 -RIGHT@452 UP@470 -UP@472 UP@490 -UP@492 LEFT@510 \
    -LEFT@512 LEFT@530 -LEFT@532 DOWN@550 -DOWN@552 B@570 -B@572";

/// The platformer's run-and-jump scenario: S7's whole tick as recorded,
/// 12,255 M plus Update 1's 20 and Update 2's 16: 12,291 M (70.0%).
#[test]
#[ignore = "pre-release: builds S7's platformer ROM and runs 600 ticks in gbcli"]
fn prerelease_measure_matches_s7_on_the_platformers_run_and_jump() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let m = worst(
        &bin,
        &Scenario {
            rom: "plat",
            case: "plat-run-jump",
            scenes: &["Level", "GameOver"],
            keys: RUN_JUMP,
            pokes: &[HERO_AT_72, LIVES_99],
            ticks: 600,
        },
    );
    agrees(m, 12_267, 12_291, 0.01, "plat run-jump");
}

/// The 8th-coin tick: S7's whole tick as recorded, 13,571 M (77.3%).
#[test]
#[ignore = "pre-release: builds S7's platformer ROM and runs it in gbcli"]
fn prerelease_measure_matches_s7_on_the_platformers_eighth_coin() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let m = worst(
        &bin,
        &Scenario {
            rom: "plat",
            case: "plat-coin8",
            scenes: &["Level", "GameOver"],
            keys: "RIGHT@1 -RIGHT@30",
            pokes: &[
                "$D012=$00,$3C,$00,$00,$6E,$00",
                "$D01E=$80,$01,$00,$01",
                "wCoins=$07",
                LIVES_99,
            ],
            ticks: 600,
        },
    );
    agrees(m, 13_466, 13_571, 0.01, "plat coin8");
}

/// Sokoban level 3's 600-tick run: S7's whole tick as recorded, 7,387 M
/// (42.1%). The measured tick is 1.10% under it, past 1%: the handler's
/// worst (a drain of 516 M) and the tick's worst fall in different frames,
/// which S7's sum of maxima adds together (the finding; S7's D10).
#[test]
#[ignore = "pre-release: builds S7's Sokoban ROM and runs 600 ticks in gbcli"]
fn prerelease_measure_matches_s7_on_sokobans_run() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let m = worst(
        &bin,
        &Scenario {
            rom: "soko",
            case: "soko-run600",
            scenes: &["Level", "TheEnd"],
            keys: SOKO_RUN,
            pokes: &[],
            ticks: 600,
        },
    );
    agrees(m, 7_306, 7_387, 0.012, "soko run600");
}
