//! Review rv116's probes of `ldh measure` (commit c149ae1b, leaf IWNaTi).

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gbcli::Serve;
use ldh_gbcli::measure::{Counter, MeasureError, Probe, SceneByte, Script, measure_ticks};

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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv116-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 04 §3 ▸ Lifecycle: "`goto` the current scene restarts it", and 06 ▸
/// Budgets exempts every non-seamless scene change. A `goto A` from scene
/// A leaves the scene byte unchanged, so the measurement gates its tick:
/// the restart (union clear, the scene record's start) is charged to A's
/// worst tick instead of being listed as an exempt change.
#[test]
#[ignore = "red probe: rv116 a goto to the current scene is gated, not exempt"]
fn rv116_a_goto_to_the_current_scene_is_exempt() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("self-goto");
    let file = dir.join("game.ldh");
    std::fs::write(
        &file,
        "game SelfGoto { target: dmg, edition: 1 }\n\nvar gy: u8 = 0\n\n\
         actor K 8x8 {\n  on press a { gy += 1 }\n}\n\n\
         scene A {\n  on press select { goto A }\n  spawn K\n  spawn K\n  spawn K\n  loop { yield }\n}\n\n\
         start A\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "measure",
            &file.display().to_string(),
            "--logic-ticks",
            "30",
            "--keys",
            "SELECT@10 -SELECT@11",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let a = &v["result"]["scenes"][0];
    assert_eq!(a["scene"], "A", "{out}");
    assert_eq!(
        a["changes"].as_array().map(Vec::len),
        Some(1),
        "tick 10 restarts A behind the display-off cut: {out}"
    );
    assert_ne!(a["worst"]["tick"], 10, "{out}");
}

/// A hand ROM shaped as ldh-gb's runtime: a u32 tick counter incremented
/// last, a VBlank handler that only raises a flag, and a tick that spins
/// `wWork` times (7 M an iteration) once, then clears it. `wTicks` starts
/// at `start`.
fn hand_rom(start: u32) -> String {
    let b = start.to_le_bytes();
    format!(
        "SECTION \"header\", ROM0[$0100]
\tnop
\tjp Start
\tds $0150 - @, 0
SECTION \"vblank vector\", ROM0[$0040]
\tjp VBlank
SECTION \"wram\", WRAM0[$C000]
wTicks:: ds 4
wReady:: db
wScene:: db
wWork:: dw
SECTION \"hram\", HRAM
hTickReady:: db
SECTION \"code\", ROM0[$0150]
Start:
\tdi
\tld sp, $E000
\txor a
\tld [wReady], a
\tld [wScene], a
\tld [wWork], a
\tld [wWork + 1], a
\tldh [hTickReady], a
\tld a, ${:02X}
\tld [wTicks], a
\tld a, ${:02X}
\tld [wTicks + 1], a
\tld a, ${:02X}
\tld [wTicks + 2], a
\tld a, ${:02X}
\tld [wTicks + 3], a
\tld a, 1
\tld [wReady], a
\txor a
\tldh [$FF0F], a
\tinc a
\tldh [$FFFF], a
\tei
MainLoop:
\thalt
\tldh a, [hTickReady]
\tand a
\tjr z, MainLoop
\txor a
\tldh [hTickReady], a
\tld a, [wWork]
\tld c, a
\tld a, [wWork + 1]
\tld b, a
\tor c
\tjr z, .done
.spin
\tdec bc
\tld a, b
\tor c
\tjr nz, .spin
\txor a
\tld [wWork], a
\tld [wWork + 1], a
.done
\tld hl, wTicks
\tinc [hl]
\tjr nz, MainLoop
\tinc hl
\tinc [hl]
\tjr nz, MainLoop
\tinc hl
\tinc [hl]
\tjr nz, MainLoop
\tinc hl
\tinc [hl]
\tjr MainLoop
VBlank:
\tpush af
\tld a, 1
\tldh [hTickReady], a
\tpop af
\treti
",
        b[0], b[1], b[2], b[3]
    )
}

fn measure_hand(
    bin: &Path,
    name: &str,
    start: u32,
    ticks: u32,
    pokes: Vec<(u32, Vec<gbcli_protocol::WriteArg>)>,
) -> Result<Vec<ldh_gbcli::measure::TickCost>, MeasureError> {
    let dir = scratch(name);
    let rom = dir.join("hand.gb");
    ldh_gbcli::build_asm(bin, &dir.join("build"), &hand_rom(start), &rom).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    let mut serve = Serve::start(bin, &dir, Some(("hand", &rom))).unwrap();
    let probe = Probe {
        ready: Some("[$C004] == 1".to_owned()),
        counter: Counter::U32(0xC000),
        scene: Some(SceneByte {
            at: 0xC005,
            names: vec!["S".to_owned()],
        }),
    };
    let script = Script {
        ticks,
        keys: Vec::new(),
        pokes,
    };
    measure_ticks(&mut serve, &probe, &script)
}

fn work(n: u16) -> gbcli_protocol::WriteArg {
    gbcli_protocol::WriteArg {
        kind: gbcli_protocol::WriteKind::Poke,
        target: "$C006".to_owned(),
        bytes: n.to_le_bytes().to_vec(),
    }
}

/// 07 ▸ `measure` and the help page: a tick past 10 frames is
/// `budget_exhausted`, exit 3 (`MeasureError::TickTooLong`). gbcli answers
/// a run whose frame budget ends before its `until` with an error
/// (`budget_exhausted`), not a stop, so `run.rs` returns
/// `MeasureError::Harness(Gbcli{..})`, which `ldh measure`'s
/// `harness_error` turns into `toolchain_missing`, exit 5, "LDH_GBCLI names
/// the binary". The tick here spins 65,535 times, about 26 frames.
/// (rv116 also ran this hand ROM green to check that a tick spanning two
/// frames is counted whole, 21,032 M over the idle tick for 3,000 spins,
/// and that the counter's carries at 255, 65,535 and 2^24 − 1 cost only
/// their incs, 7 M each, and stop neither early nor late.)
#[test]
#[ignore = "red probe: rv116 a tick past 10 frames is a harness error, not TickTooLong"]
fn rv116_a_tick_past_ten_frames_is_tick_too_long() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let e = measure_hand(&bin, "long", 0, 6, vec![(3, vec![work(0xFFFF)])]).unwrap_err();
    assert!(
        matches!(e, MeasureError::TickTooLong { tick: 3, .. }),
        "{e:?}"
    );
}
