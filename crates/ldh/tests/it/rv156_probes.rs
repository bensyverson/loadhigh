//! Review rv156's probes of commits 2704f037 (one check per verb) and
//! 2fac3673 (a cut's between-ticks wait exempt from `ldh measure`). The
//! ROM cases need gbcli: `LDH_GBCLI`, else a sibling checkout's debug
//! build; without one they say so and pass.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh_gbcli::Serve;
use ldh_gbcli::measure::{Probe, Script, TickCost, measure_ticks, report};
use ldh_ir::Layout;
use ldh_oracle::gbcli::Symbols;

const FRAME_M: u64 = 17_556;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv156-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `src` with `ldh build` and measures `ticks` ticks through the
/// verb's own measurement, with no keys.
fn costs(bin: &Path, name: &str, src: &str, ticks: u32) -> (Vec<TickCost>, Vec<String>) {
    let dir = scratch(name);
    let path = dir.join("g.ldh");
    std::fs::write(&path, src).unwrap();
    let rom = dir.join("g.gb");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg(&path)
        .arg("--out")
        .arg(&rom)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let layout: Layout =
        serde_json::from_str(&std::fs::read_to_string(rom.with_extension("layout.json")).unwrap())
            .unwrap();
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let probe = Probe::from_layout(&layout, |a| symbols.resolve(a)).unwrap();
    assert!(
        probe.cut.is_some() || !src.contains("cut"),
        "a cut ROM has its probe"
    );
    let store = dir.join(".gbcli");
    std::fs::create_dir_all(&store).unwrap();
    let mut serve = Serve::start(bin, &dir, Some(("rv156", &rom))).unwrap();
    let script = Script {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let c = measure_ticks(&mut serve, &probe, &script).unwrap_or_else(|e| panic!("{e:?}"));
    let names = probe.scene.as_ref().map_or(Vec::new(), |s| s.names.clone());
    (c, names)
}

fn one_scene(body: &str) -> String {
    format!(
        "game CutWait {{ target: dmg, edition: 1 }}
var n: u16 = 0
var k: u8 = 0
scene S {{
  text \"HI\" at (1, 1)
  every frame {{ k += 1 }}
  wait 4
  cut {{
{body}
  }}
  wait 99
}}
start S
"
    )
}

const HEAVY: &str = "    repeat 200 {\n      repeat 10 { n += 1 }\n    }";
const LIGHT: &str = "    n += 1";

fn m_of(c: &[TickCost], tick: u32) -> (u64, u64) {
    let t = c.iter().find(|c| c.tick == tick).unwrap();
    (t.m, t.cut_wait)
}

/// The subtraction is exact: the tick after a heavy cut is gated on what
/// the tick after a light cut costs, so the wait neither leaks into the
/// tick nor takes the tick's own work with it.
#[test]
fn the_tick_after_a_heavy_cut_costs_what_it_costs_after_a_light_one() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (heavy, _) = costs(&bin, "heavy", &one_scene(HEAVY), 8);
    let (light, _) = costs(&bin, "light", &one_scene(LIGHT), 8);
    let (hm, hw) = m_of(&heavy, 5);
    let (lm, lw) = m_of(&light, 5);
    eprintln!("heavy tick 5: m {hm} wait {hw}; light tick 5: m {lm} wait {lw}");
    eprintln!("heavy: {heavy:?}");
    eprintln!("light: {light:?}");
    assert!(hw > FRAME_M && lw > 0 && lw < hw);
    assert!(hm.abs_diff(lm) < 200, "heavy {hm} against light {lm}");
    // And no other tick carries a wait.
    assert!(heavy.iter().filter(|c| c.cut_wait > 0).count() == 1);
    // The gated tick 5 is no cheaper than an ordinary tick: nothing of its
    // own work was taken out with the wait.
    let (m6, _) = m_of(&heavy, 6);
    assert!(hm + 50 >= m6, "tick 5 {hm} against tick 6 {m6}");
}

/// A body that goes to another scene: the wait falls before the new
/// scene's first tick, which runs with the display off; the wait is
/// listed under the old scene and the tick stays exempt.
#[test]
fn a_cut_whose_body_goes_to_another_scene() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game CutGo {{ target: dmg, edition: 1 }}
var n: u16 = 0
var k: u8 = 0
scene S {{
  text \"HI\" at (1, 1)
  every frame {{ k += 1 }}
  wait 4
  cut {{
{HEAVY}
    goto T
  }}
  wait 99
}}
scene T {{
  text \"HO\" at (1, 1)
  every frame {{ k += 1 }}
  wait 99
}}
start S
"
    );
    let (c, names) = costs(&bin, "goto", &src, 9);
    eprintln!("{c:?}");
    let r = report(&c, &names, FRAME_M);
    eprintln!("{r:?}");
    let s = &r.scenes[0];
    assert_eq!(s.cut_waits.len(), 1, "{r:?}");
    assert_eq!(s.cut_waits[0].tick, 5);
    let t5 = c.iter().find(|c| c.tick == 5).unwrap();
    assert_eq!(t5.display_off, Some(true), "{t5:?}");
    assert!(r.overruns().is_empty(), "{r:?}");
    assert!(
        r.scenes
            .iter()
            .all(|s| s.worst.is_none_or(|w| w.m < FRAME_M))
    );
}

/// Two cuts one after the other: each wait is listed apart, before its
/// own tick, and each tick after a wait is gated on its own cycles.
#[test]
fn two_cuts_in_a_row() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game CutTwo {{ target: dmg, edition: 1 }}
var n: u16 = 0
var k: u8 = 0
scene S {{
  text \"HI\" at (1, 1)
  every frame {{ k += 1 }}
  wait 4
  cut {{
{HEAVY}
  }}
  cut {{
{HEAVY}
  }}
  wait 99
}}
start S
"
    );
    let (c, names) = costs(&bin, "two", &src, 10);
    eprintln!("{c:?}");
    let waits: Vec<_> = c.iter().filter(|c| c.cut_wait > 0).collect();
    assert_eq!(waits.len(), 2, "{c:?}");
    assert!(waits.iter().all(|w| w.cut_wait > FRAME_M && w.m < FRAME_M));
    let r = report(&c, &names, FRAME_M);
    assert!(r.overruns().is_empty(), "{r:?}");
}

/// A cut as a scene's first statement, armed in power-on's display-off
/// tick 0 (Errata 87): its body runs right after tick 0, in tick 1's run.
#[test]
fn a_cut_armed_in_the_first_tick() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game CutFirst {{ target: dmg, edition: 1 }}
var n: u16 = 0
var k: u8 = 0
scene S {{
  text \"HI\" at (1, 1)
  every frame {{ k += 1 }}
  cut {{
{HEAVY}
  }}
  wait 99
}}
start S
"
    );
    let (c, names) = costs(&bin, "first", &src, 6);
    eprintln!("{c:?}");
    let waits: Vec<_> = c.iter().filter(|c| c.cut_wait > 0).collect();
    assert_eq!(waits.len(), 1, "{c:?}");
    assert_eq!(waits[0].tick, 1, "{c:?}");
    assert!(waits[0].m < FRAME_M, "{c:?}");
    let r = report(&c, &names, FRAME_M);
    assert!(r.overruns().is_empty(), "{r:?}");
}

// --- 2704f037: a game with an error is check_failed before anything else.

const BAD: &str = "game Bad { target: dmg, edition: 1 }
var hp: u8 = 30
proc strike(total: u16) {
  hp = total
}
scene S {
  wait 1
}
start S
";

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .current_dir(dir)
        .args(args)
        .env("LDH_GBCLI", "/nonexistent/gbcli")
        .output()
        .unwrap()
}

/// A check error outranks a bad key script, a missing gbcli (for --shot,
/// build and measure) and an unwritable --out, in every verb, as before.
#[test]
fn a_check_error_outranks_every_later_failure_in_every_verb() {
    let dir = scratch("bad");
    std::fs::write(dir.join("bad.ldh"), BAD).unwrap();
    let cases: [&[&str]; 9] = [
        &["run", "bad.ldh", "--keys", "@@nonsense"],
        &[
            "trace",
            "bad.ldh",
            "--logic-ticks",
            "5",
            "--keys",
            "@@nonsense",
        ],
        &["test", "bad.ldh"],
        &["run", "bad.ldh", "--shot", "x.png"],
        &["measure", "bad.ldh", "--keys-file", "missing.keys"],
        &["build", "bad.ldh", "--out", "/nonexistent/dir/x.gb"],
        &["ir", "bad.ldh"],
        &["measure", "bad.ldh", "--keys", "@@nonsense"],
        &["run", "bad.ldh", "--keys-file", "missing.keys"],
    ];
    for args in cases {
        let o = ldh(&dir, args);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(4), "{args:?}: {err}");
        assert!(err.starts_with("ldh: check_failed: "), "{args:?}: {err}");
    }
}

/// 04 §7 lets a cut take as long as it needs, and 06 Revision 615 exempts
/// its wait; but the run that carries the wait is still bounded at
/// TICK_FRAMES (120) frames, so a wait past 120 frames fails the
/// measurement (TickTooLong) instead of being listed apart.
#[test]
fn a_cut_longer_than_ten_frames_is_measured() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let long = "    repeat 3000 {\n      repeat 10 { n += 1 }\n    }";
    let (c, _) = costs(&bin, "long", &one_scene(long), 8);
    let (m, wait) = m_of(&c, 5);
    assert!(wait > 10 * FRAME_M && m < FRAME_M, "{c:?}");
}
