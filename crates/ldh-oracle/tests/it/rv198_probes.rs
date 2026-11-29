//! Review rv198's probes of a58df342 (a tick's sound stepped only beside
//! its published frame; hTickReady's 2 for the display off, one byte
//! tested before MainLoop's and QBlock's halts).

use crate::halt_windows::{SLACK_QUARTERS, tick_window};

/// F1: the tick's own dispatch in MainLoop (hTickReady 1) runs with
/// interrupts off from the `di` through `.tick`'s `ei` and the instruction
/// after it, `call RasterSettle` in a band program: 17 M, past the
/// shortest band HBlank's 12.75 M. Before a58df342 the path was 14 M
/// (`jr nz, .tick` taken); the one-byte dispatch added `jr z, MainSleep`
/// not taken and `dec a`. halt_windows.rs ▸
/// main_codes_interrupts_off_windows_fit_the_shortest_band_hblank counts
/// only the path that sleeps. This window runs just after the take's
/// `reti`, which a sound step (after step 4's `ei`) can move into the
/// visible lines.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_main_loops_tick_dispatch_fits_the_shortest_band_hblank() {
    let (raster, path) = tick_window(&["QUEUE", "RASTER"]);
    assert!(
        raster * 4 <= SLACK_QUARTERS,
        "MainLoop's tick path with RASTER: {raster} M, over 12.75 M: {path:?}"
    );
}

/// The same path without bands, 12 M, fits: the counter itself is sound.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_main_loops_tick_dispatch_without_bands_fits() {
    let (plain, path) = tick_window(&["QUEUE"]);
    assert_eq!(plain, 12, "{path:?}");
}

const WAVE: &str = "let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]";

fn ball_art() -> Vec<ldh_ir::lir::SheetArt> {
    vec![ldh_ir::lir::SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }]
}

/// Bands by line on both axes from line 0, four voices marked every tick
/// (so each take's sound step runs long after step 4's `ei` and its `reti`
/// lands in the visible lines), ten objects on one line moving down a
/// pixel a tick from `top` to `bottom`, and `text` each tick to vary the
/// drain.
fn source(top: u8, bottom: u8, text: &str) -> String {
    format!(
        r#"game D {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
use std.sound
{WAVE}
var t: u8 = 0
raster a scroll.x {{
  lines 0..144: WAVE[(line +% t) & 31]
}}
raster b scroll.y {{
  lines 0..144: WAVE[line & 31]
}}
actor Ball 8x8 sprite ball {{
  every frame {{
    pos.y += 1
    if pos.y > {bottom} {{ pos.y = {top} }}
  }}
}}
pool balls: Ball[10]
scene Main {{
  voices all
  raster a
  raster b
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, {top})) in balls }}
  loop {{
    t +%= 1
    sound.pulse(.one, sound.Tone(), sound.pitch(36 + (t & 7)))
    sound.pulse(.two, sound.Tone(), sound.pitch(40))
    sound.wave(.full, sound.pitch(36))
    sound.noise(.short, sound.Env(), 40)
{text}    yield
  }}
}}
start Main
"#
    )
}

fn frames_agree(name: &str, source: &str, frames: u32) {
    if let Some(bad) = crate::drawn_frames::every_frame_with(name, source, frames, &ball_art()) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

/// F1 dynamically: the ten objects sweep the lines just after the take's
/// `reti` (lines 0 to 40), where MainLoop's tick dispatch runs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_bands_beside_four_voices_and_objects_near_the_take_agree() {
    frames_agree("rv198-top", &source(0, 40, ""), 240);
}

/// The same with a drain each tick, so the take's `reti` lands later.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_bands_beside_four_voices_a_drain_and_objects_near_the_take_agree() {
    let text = "    text \"ABCDEFGHIJKLMNOPQRST\" at (0, 2) on bg\n    text \"ABCDEFGHIJKLMNOPQRST\" at (0, 3) on bg\n";
    frames_agree("rv198-top-text", &source(0, 40, text), 240);
}

/// Runs `source`'s ROM `frames` frames, stopping at the first STAT dispatch
/// whose return address is `ret` (a request main code held off until the
/// instruction before `ret` ended); the stop's reads, or None.
fn stat_held_at(name: &str, source: &str, frames: u64, ret: &str) -> Option<String> {
    use gbcli_protocol::{ErrorCode, Op, RunArgs};
    use ldh_oracle::gbcli::{HarnessError, Serve};
    let bin = crate::support::gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(&checked, &ball_art()).expect("lowers"),
    );
    let asm = ldh_gb::emit(&lir).expect("emits");
    assert!(asm.contains("DEF RASTER EQU 1") && asm.contains("DEF SOUND EQU 1"));
    let work = crate::support::workdir("rv198", name);
    let rom = crate::built_roms::build(&bin, &work, name, &asm)?;
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let ran = serve.call(Op::Run(RunArgs {
        until: Some(format!("pc == $0048 && u16[sp] == {ret}")),
        frames: Some(frames),
        read: vec!["u16[wTicks]".to_owned(), "ly".to_owned(), "mode".to_owned()],
        ..RunArgs::default()
    }));
    match ran {
        Err(HarnessError::Gbcli { error, .. }) if error.code == ErrorCode::BudgetExhausted => None,
        Err(e) => panic!("{name}: {e}"),
        Ok(made) => Some(format!("{:?} {:?}", made.stop, made.reads)),
    }
}

/// F1 reached, before the fix: a band line's STAT request held by MainLoop's
/// tick dispatch returned to RasterSettle, the `call` after `.tick`'s `ei`.
/// With the `nop` between them IME is on before the call, so a request
/// pending at the `ei` dispatches after the `nop` (returning to the call)
/// and one arriving during the call dispatches after it, at most 6 M late:
/// a return to RasterSettle no longer says "held", so the probe's stop now
/// asserts the other side, that a request that returns to RasterSettle
/// did so with the display's HBlank still running (mode 0) on its line,
/// as a request that arrived during the call does. The window's length
/// itself is pinned by the count above.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_a_band_request_at_the_tick_dispatch_returns_in_hblank() {
    held_returns_in_hblank(120);
}

/// The same over 600 frames: the full drain's request still falls at the
/// dispatch, and the plain tick's does not (it has no drain to hold one),
/// which the 120-frame test cannot tell apart from a search that stopped
/// too early. The predicate's every-instruction cadence makes it about 6 s.
#[test]
#[ignore = "pre-release: about 6 s; prerelease_rv198_a_band_request_at_the_tick_dispatch_returns_in_hblank covers 120 frames and is pre-release too (the held-full stop falls at frame 53)"]
fn prerelease_rv198_a_band_request_at_the_tick_dispatch_returns_in_hblank_over_600_frames() {
    held_returns_in_hblank(600);
}

/// The full drain's request is held by the tick dispatch and returns in
/// HBlank (mode 0); the plain tick's never is, and asserting the absence
/// is the check the `if let Some` above used to skip (review e1rev-tests
/// F4): the search is not silent when it finds nothing.
fn held_returns_in_hblank(frames: u64) {
    let full = format!("rv198-held-full-{frames}");
    let stop = stat_held_at(&full, &source(0, 40, WHOLE_BUDGET), frames, "RasterSettle")
        .unwrap_or_else(|| panic!("{full}: no held request in {frames} frames"));
    assert!(stop.contains("value: Some(0)"), "{full}: {stop}");
    let plain = format!("rv198-held-{frames}");
    assert!(
        stat_held_at(&plain, &source(0, 40, ""), frames, "RasterSettle").is_none(),
        "{plain}: a plain tick has no drain, so no request is held at the dispatch"
    );
}

/// Six rows of 20 and a text of 7: with the group's header, 170 units
/// (rv196_probes.rs's), so the take's drain runs to the budget.
const WHOLE_BUDGET: &str = r#"    text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
    text "ABCDEFG" at (0, 8) on bg
"#;

/// F1 beside full drains: the frames drawn.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv198_bands_beside_four_voices_a_full_drain_and_objects_near_the_take_agree() {
    frames_agree("rv198-top-full", &source(0, 40, WHOLE_BUDGET), 240);
}

/// F1 beside full drains, the objects kept to the lines where the held
/// request was seen (line 6), over more frames. Green on its first run:
/// a held request is late past the slack only when it lands in the
/// window's first few M on a line ten objects and fine scroll shorten.
#[test]
#[ignore = "pre-release: rv198 F1's longer frame sweep, about 5 s"]
fn prerelease_rv198_bands_beside_a_full_drain_and_objects_at_line_six_agree() {
    frames_agree("rv198-six-full", &source(0, 12, WHOLE_BUDGET), 900);
}

/// The stop above can fire: any STAT dispatch stops it (the probe is not
/// green because its condition never holds).
#[test]
fn rv198_the_held_probe_sees_stat_dispatches() {
    if crate::support::gbcli().is_none() {
        return;
    }
    let any = stat_held_at("rv198-any", &source(0, 40, ""), 60, "u16[sp]");
    assert!(any.is_some(), "no STAT dispatch seen");
}
