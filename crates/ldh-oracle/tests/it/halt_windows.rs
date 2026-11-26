//! Leaf WcEyHo: MainLoop's wait (ldh-gb runtime.asm) tests hTickReady
//! and hLcdOff with interrupts off and halts with them still off, so no
//! VBlank can land between the test and the `halt`. Before, one landing
//! there either set hTickReady and the `halt` slept to the next VBlank (a
//! lag frame only the ROM had; with a HUD, the split's STAT wake started
//! the tick mid-frame), or, a scene change's cut, turned the display off
//! and the `halt` never woke.
//!
//! The windows were a few M-cycles wide, so each probe here is pinned:
//! its start values put a tick's end in the window on the ROM as built
//! before the fix (found by the sweeps at the bottom, which reach them
//! from far off). The invariant they check is the fix's own: the `halt`
//! (`MainSleep`) never begins with a tick ready or the display off. The
//! pinned timing drifts as the lowering changes; the invariant
//! does not, which is why the sweeps run it over many tick lengths.

use gbcli_protocol::{ErrorCode, Op, RunArgs};
use ldh_oracle::gbcli::{HarnessError, Serve};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, pre_release_wall_guard, workdir};

/// What MainLoop must never do: halt with a tick ready or with the display
/// off. IME is not tested: every jump to `MainSleep` follows MainLoop's
/// `di`, so it is off there by construction (review rv144); the harm of
/// halting with it on, a VBlank between the test and the `halt`, is what
/// the flags catch.
/// With a write queue the main loop tests one byte (leaf nm5d5K):
/// `hTickReady` is 2 exactly while `hLcdOff` is set, so at MainLoop the
/// two must agree.
const BAD_HALT: &str = "(pc == MainSleep && ([hTickReady] != 0 || [hLcdOff] != 0)) \
     || (pc == MainLoop && [hLcdOff] != 0 && [hTickReady] != 2) \
     || (pc == MainLoop && [hLcdOff] == 0 && [hTickReady] == 2)";
/// The same in a program with no write queue, whose display never goes off.
const BAD_HALT_NO_QUEUE: &str = "pc == MainSleep && [hTickReady] != 0";

/// Each tick busy-waits one loop pass longer than the last, from `lim`, and
/// draws a text, so ticks end all over the frame. `hud` is a line in the
/// scene; `text` false leaves the program with no write queue.
fn lag_sweep(n: u8, lim: u16, hud: &str, text: bool) -> String {
    let (first, every) = if text {
        (
            "  text \"AB\" at (0, 1) on bg\n",
            "    text \"N{n}\" at (0, 2) on bg\n",
        )
    } else {
        ("", "")
    };
    format!(
        r#"game LagSweep {{ target: dmg, edition: 1 }}
var n: u8 = {n}
var i: u16 = 0
var lim: u16 = {lim}
scene S {{
{hud}{first}  loop {{
    n += 1
    lim += 1
    i = 0
    while i < lim max 4000 {{ i += 1 }}
{every}    yield
  }}
}}
start S
"#
    )
}

/// Each start of S busy-waits one pass longer than the last, from `n`, then
/// restarts S, so each start's cut lands at another point after its tick.
fn cut_sweep(n: u16) -> String {
    format!(
        r#"game CutSweep {{ target: dmg, edition: 1 }}
var n: u16 = {n}
var i: u16 = 0
scene S {{
  text "AB" at (0, 1) on bg
  yield
  n += 1
  i = 0
  while i < n max 4000 {{ i += 1 }}
  goto S
}}
start S
"#
    )
}

/// Builds `source` and runs it `frames` frames from boot, stopping if
/// [`BAD_HALT`] ever holds; panics with the stop if it does.
fn never_halts_badly(
    name: &str,
    source: &str,
    frames: u64,
    guard: Option<gbcli_protocol::WallGuardSeconds>,
) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        return;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("halt-windows", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let bad = if sym.lines().any(|l| l.ends_with(" hLcdOff")) {
        BAD_HALT
    } else {
        BAD_HALT_NO_QUEUE
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    serve.set_wall_guard(guard);
    let ran = serve.call(Op::Run(RunArgs {
        until: Some(bad.to_owned()),
        frames: Some(frames),
        read: vec!["u16[wTicks]".to_owned(), "ly".to_owned()],
        ..RunArgs::default()
    }));
    match ran {
        Err(HarnessError::Gbcli { error, .. }) if error.code == ErrorCode::BudgetExhausted => {}
        Err(e) => panic!("{name}: {e}"),
        Ok(made) => panic!(
            "{name}: halted with a tick ready or the display off, or hTickReady and hLcdOff disagreed: {:?} {:?}",
            made.stop, made.reads
        ),
    }
}

/// The pre-fix ROM halted at tick 10, VBlank's line 146, with the frame
/// taken and hTickReady set.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_tick_that_ends_just_before_vblank_does_not_halt_past_it() {
    never_halts_badly("lagpin", &lag_sweep(123, 759, "", true), 36, None);
}

/// With a HUD the pre-fix ROM, halted there, woke at the split and began
/// the tick mid-frame.
#[test]
#[ignore = "pre-release: about 0.9 s alone; a_tick_that_ends_just_before_vblank_does_not_halt_past_it stays warm, and the sweep covers the hud"]
fn prerelease_a_hud_tick_that_ends_just_before_vblank_does_not_halt_past_it() {
    never_halts_badly(
        "laghudpin",
        &lag_sweep(117, 753, "  hud top 1\n", true),
        36,
        None,
    );
}

/// The pre-fix ROM halted at tick 10 (n = 1980) with the cut's display
/// off, for ever.
#[test]
#[ignore = "pre-release: about 1.2 s alone; a_cut_that_lands_just_before_the_halt_agrees stays warm"]
fn prerelease_a_cut_that_lands_just_before_the_halt_does_not_hang() {
    never_halts_badly("cutpin", &cut_sweep(1975), 45, None);
}

/// The same program through the oracle: a hang is a ROM that stops
/// ticking, which the comparison reports.
#[test]
fn a_cut_that_lands_just_before_the_halt_agrees() {
    must_agree("haltcut", &cut_sweep(1975), &ticks(24));
}

const RUNTIME_ASM: &str = include_str!("../../../ldh-gb/src/runtime.asm");
const QUEUE_ASM: &str = include_str!("../../../ldh-gb/src/queue.asm");

/// Pan Docs' shortest HBlank (87 dots: ten objects, fine scroll) leaves a
/// band line's handler 12.75 M for a request's delay (06 ▸ VBlank handler,
/// Revision 1026), so every interrupts-off window main code runs with the
/// display on must end within it.
pub(crate) const SLACK_QUARTERS: u32 = 51;

/// M-cycles from the `di` after `label` to the earliest dispatch, as 06 ▸
/// VBlank handler counts them: the instructions after the `di` along the
/// path that sleeps (a conditional `jr` to `MainSleep` taken, any other
/// not), then 3 for the `halt` and the halt bug's two `ei`, or 4 for a
/// `reti`. `IF DEF(sym)` blocks are read with `defined` defined.
fn window(src: &str, label: &str, defined: &[&str]) -> u32 {
    let lines: Vec<&str> = src
        .lines()
        .map(|l| l.split(';').next().unwrap_or("").trim())
        .collect();
    let find = |name: &str| {
        lines
            .iter()
            .position(|l| *l == format!("{name}:") || *l == name)
            .unwrap_or_else(|| panic!("no label {name}"))
    };
    let mut at = find(label) + 1;
    let mut skip: Vec<bool> = Vec::new();
    let mut started = false;
    let mut m = 0;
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
            let top = skip.pop().expect("an ELSE in an IF");
            skip.push(!top);
            continue;
        }
        if l == "ENDC" {
            skip.pop();
            continue;
        }
        if l.is_empty() || l.ends_with(':') || l.starts_with('.') || skip.iter().any(|s| *s) {
            continue;
        }
        if !started {
            started = l == "di";
            continue;
        }
        let ins: String = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(target) = ins.strip_prefix("jr ").and_then(|j| j.split_once(", ")) {
            if target.1 == "MainSleep" {
                m += 3;
                at = find(target.1) + 1;
            } else {
                m += 2;
            }
            continue;
        }
        m += match ins.as_str() {
            "halt" => return m + 3,
            "reti" => return m + 4,
            "and a" | "dec a" | "inc a" | "nop" => 1,
            "ldh [c], a" | "ldh a, [c]" | "ld [hl], a" => 2,
            "res 0, [hl]" => 4,
            i if i.starts_with("ldh ") => 3,
            other => panic!("{label}: no cost for `{other}`"),
        };
    }
}

/// The cost in M of one instruction on the path MainLoop takes when
/// hTickReady is 1: conditional `jr`s to `MainSleep` not taken, to `.tick`
/// taken.
pub(crate) fn cost(ins: &str) -> u32 {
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
pub(crate) fn tick_window(defined: &[&str]) -> (u32, Vec<String>) {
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

/// nm5d5K: MainLoop's test before its `halt` was 16 M and QBlock's wait
/// 15 M; one byte tested before each `halt` brings them under 12.75 M,
/// beside Publish's two stores.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_main_codes_interrupts_off_windows_fit_the_shortest_band_hblank() {
    let q = ["QUEUE"];
    let found = [
        ("MainLoop", window(RUNTIME_ASM, "MainLoop", &q)),
        ("QBlock", window(QUEUE_ASM, ".wait", &q)),
        ("Publish", window(QUEUE_ASM, "Publish", &q)),
    ];
    let tick = [
        ("MainLoop tick", tick_window(&q).0),
        ("MainLoop tick, bands", tick_window(&["QUEUE", "RASTER"]).0),
    ];
    let over: Vec<_> = found
        .iter()
        .chain(tick.iter())
        .filter(|(_, m)| m * 4 > SLACK_QUARTERS)
        .collect();
    assert!(
        over.is_empty(),
        "over 12.75 M: {over:?} (all: {found:?} {tick:?})"
    );
}

/// The sweeps that found the pins, from far off: a tick's end crosses the
/// frame's end three times, with and without a HUD and a queue, and the
/// cut's point moves through 100 scene starts.
#[test]
#[ignore = "pre-release: sweeps tick lengths at gbcli's every-instruction stop test (about 90 s)"]
fn prerelease_halt_windows_sweep() {
    let long = Some(pre_release_wall_guard());
    never_halts_badly("lagsweep", &lag_sweep(0, 380, "", true), 900, long);
    never_halts_badly(
        "laghudsweep",
        &lag_sweep(0, 380, "  hud top 1\n", true),
        900,
        long,
    );
    never_halts_badly("lagnoqueue", &lag_sweep(0, 380, "", false), 900, long);
    never_halts_badly("cutsweep", &cut_sweep(1890), 700, long);
}
