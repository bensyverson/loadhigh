//! Review rv198's probes of a58df342 (a tick's sound stepped only beside
//! its published frame; hTickReady's 2 for the display off, one byte
//! tested before MainLoop's and QBlock's halts).

const RUNTIME_ASM: &str = include_str!("../../../ldh-gb/src/runtime.asm");

/// Pan Docs' shortest HBlank leaves a band line's handler 12.75 M for a
/// request's delay (06 ▸ VBlank handler, Revision 1026), in quarters.
const SLACK_QUARTERS: u32 = 51;

/// The cost in M of one instruction on the path MainLoop takes when
/// hTickReady is 1: conditional `jr`s to `MainSleep` not taken, to `.tick`
/// taken.
fn cost(ins: &str) -> u32 {
    match ins {
        "and a" | "dec a" | "xor a" | "ei" | "nop" => 1,
        "jr z, MainSleep" => 2,
        "jr z, .tick" => 3,
        i if i.starts_with("ldh ") => 3,
        i if i.starts_with("call ") => 6,
        other => panic!("no cost for `{other}`"),
    }
}

/// M-cycles from MainLoop's `di` to the earliest dispatch on the path a
/// tick starts by (hTickReady 1, a VBlank's take just returned): the
/// instructions after the `di` through `.tick`'s `ei` and the one
/// instruction `ei` delays the dispatch past, `IF DEF(sym)` read with
/// `defined`.
fn tick_window(defined: &[&str]) -> (u32, Vec<String>) {
    let lines: Vec<&str> = RUNTIME_ASM
        .lines()
        .map(|l| l.split(';').next().unwrap_or("").trim())
        .collect();
    let mut at = lines.iter().position(|l| *l == "MainLoop:").unwrap() + 1;
    let mut skip: Vec<bool> = Vec::new();
    let (mut started, mut jumped, mut after_ei) = (false, false, false);
    let mut m = 0;
    let mut path = Vec::new();
    loop {
        let l = lines[at];
        at += 1;
        if let Some(sym) = l.strip_prefix("IF DEF(").and_then(|s| s.strip_suffix(')')) {
            skip.push(!defined.contains(&sym));
            continue;
        }
        if l.starts_with("IF ") {
            skip.push(true);
            continue;
        }
        if l == "ELSE" {
            let top = skip.pop().unwrap();
            skip.push(!top);
            continue;
        }
        if l == "ENDC" {
            skip.pop();
            continue;
        }
        if l.is_empty() || l.ends_with(':') || skip.iter().any(|s| *s) {
            continue;
        }
        if l.starts_with('.') {
            continue;
        }
        if !started {
            started = l == "di";
            continue;
        }
        let ins: String = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !jumped && ins == "jr z, .tick" {
            m += cost(&ins);
            path.push(ins);
            jumped = true;
            at = lines.iter().position(|l| *l == ".tick").unwrap() + 1;
            continue;
        }
        m += cost(&ins);
        path.push(ins.clone());
        if after_ei {
            return (m, path);
        }
        if jumped && ins == "ei" {
            after_ei = true;
        }
    }
}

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
#[ignore = "red probe: rv198 F1, MainLoop's tick dispatch is 17 M with interrupts off beside bands"]
fn rv198_main_loops_tick_dispatch_fits_the_shortest_band_hblank() {
    let (raster, path) = tick_window(&["QUEUE", "RASTER"]);
    assert!(
        raster * 4 <= SLACK_QUARTERS,
        "MainLoop's tick path with RASTER: {raster} M, over 12.75 M: {path:?}"
    );
}

/// The same path without bands, 12 M, fits: the counter itself is sound.
#[test]
fn rv198_main_loops_tick_dispatch_without_bands_fits() {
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
fn rv198_bands_beside_four_voices_and_objects_near_the_take_agree() {
    frames_agree("rv198-top", &source(0, 40, ""), 240);
}

/// The same with a drain each tick, so the take's `reti` lands later.
#[test]
fn rv198_bands_beside_four_voices_a_drain_and_objects_near_the_take_agree() {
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

/// F1 reached: a band line's STAT request held by MainLoop's tick dispatch
/// (its dispatch returns to RasterSettle, the `call` after `.tick`'s `ei`).
/// A held request is late by up to the window's 17 M; whether one lands on
/// a line ten objects shorten is the frame probes' question.
#[test]
#[ignore = "red probe: rv198 F1, a band request waits behind MainLoop's tick dispatch"]
fn rv198_no_band_request_waits_behind_the_tick_dispatch() {
    let held = stat_held_at("rv198-held", &source(0, 40, ""), 600, "RasterSettle");
    assert!(held.is_none(), "held: {held:?}");
    let full = stat_held_at(
        "rv198-held-full",
        &source(0, 40, WHOLE_BUDGET),
        600,
        "RasterSettle",
    );
    assert!(full.is_none(), "held beside a full drain: {full:?}");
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
fn rv198_bands_beside_four_voices_a_full_drain_and_objects_near_the_take_agree() {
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
