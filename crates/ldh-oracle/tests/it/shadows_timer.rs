//! Leaf ueUfmv, the first two steps of project/2026-11-19-cut-on-the-rom.md:
//! 06 ▸ Interrupts step 2's register shadows as one block (shadows.asm),
//! which the camera's SCX and SCY moved into, present only in a program
//! that has a shadowed register; and 04 §7's Timer audio tick while the
//! LCD is off (TAC at 4,096 Hz, TMA = 188, `SoundStep` from the timer
//! until the next VBlank), present only in a program with sound. A
//! program with neither emits none of either, so its bytes are what
//! they were (the platformer's and Sokoban's ROMs are compared by `cmp`
//! in the leaf's report). The timer's steps are not in the trace: the
//! oracle sees only that a program with sound still agrees
//! (pong_tones.rs).

use crate::support::repo;

fn emitted(name: &str, source: &str) -> String {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        Box::leak(name.to_owned().into_boxed_str()),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    ldh_gb::emit(&lir).expect("emits")
}

const CAMERA: &str = r#"game Cam { target: dmg, edition: 1 }
var seen: px = 0
scene Room {
  loop {
    camera.x += 3
    seen = camera.x
    yield
  }
}
start Room
"#;

const PLAIN: &str = r#"game Plain { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  text "HI" at (1, 1)
  loop { n += 1
    yield }
}
start S
"#;

/// 01's Pong, whose tones reach std.sound.
fn pong01() -> String {
    std::fs::read_to_string(repo().join("examples/pong/pong.ldh")).unwrap()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_publishes_its_scroll_through_the_shadow_block() {
    let asm = emitted("cam.ldh", CAMERA);
    for want in [
        "SECTION \"shadows.asm",
        "DEF SHADOWS EQU 1",
        "ShadowsPublish:",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
    // Its callers, VBlank's step 2 and the display-off FlushPublished,
    // are the write queue's (the ROM's scroll: the_scroll_follows_the_…).
    assert!(
        assembled(&asm, "call ShadowsPublish"),
        "no `call ShadowsPublish` the ROM assembles"
    );
    assert!(
        !asm.contains("CameraScroll"),
        "the camera's own publish is gone"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_with_no_shadowed_register_emits_no_shadow_block() {
    let asm = emitted("plain.ldh", PLAIN);
    for not in ["SECTION \"shadows.asm", "DEF SHADOWS", "ShadowsPublish:"] {
        assert!(!asm.contains(not), "`{not}` in a program with no shadow");
    }
}

#[test]
fn a_program_with_sound_paces_its_sound_by_the_timer_while_the_lcd_is_off() {
    let asm = emitted("pong01.ldh", &pong01());
    for want in [
        "DEF TIMER EQU 1",
        "SECTION \"timer.asm",
        "ROM0[$0050]",
        "jp TimerSound",
        "TimerSound:",
        "DEF rTAC EQU $FF07",
        "DEF TIMER_TMA EQU 188",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
    // In every program's text, behind `IF DEF(TIMER)` (and the cut's
    // behind `IF DEF(QUEUE)`): assembled only here.
    for call in ["call TimerStart", "call nz, TimerStop"] {
        assert!(assembled(&asm, call), "no `{call}` the ROM assembles");
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_with_no_sound_has_no_timer() {
    for (name, source) in [("plain.ldh", PLAIN), ("cam.ldh", CAMERA)] {
        let asm = emitted(name, source);
        // runtime.asm's own lines are behind `IF DEF(TIMER)`.
        for not in [
            "DEF TIMER",
            "SECTION \"timer.asm",
            "ROM0[$0050]",
            "TimerSound:",
        ] {
            assert!(!asm.contains(not), "`{not}` in {name}, which has no sound");
        }
        for call in ["call TimerStart", "call nz, TimerStop"] {
            assert!(!assembled(&asm, call), "`{call}` assembled in {name}");
        }
    }
}

/// Whether some line of `asm` whose code is `line` is assembled: every
/// `IF` / `ELIF` / `ELSE` around it taken, each condition `DEF(X)`,
/// `!DEF(X)` or such terms joined by `&&`, X being defined by a `DEF X
/// EQU` or a label. A call behind a guard the program does
/// not define is text the ROM never runs (review rv149 F2: these tests
/// read only that the text was there, which every program carries).
fn assembled(asm: &str, line: &str) -> bool {
    let defined = |x: &str| {
        asm.lines().any(|l| {
            let l = l.trim();
            l.strip_prefix("DEF ")
                .is_some_and(|r| r.split_whitespace().next() == Some(x))
                || l.strip_prefix(x).is_some_and(|r| r.starts_with(':'))
        })
    };
    let guard = |l: &str, kw: &str| l.strip_prefix(kw).map(|r| r.trim().to_owned());
    let holds = |cond: &str| {
        cond.split("&&").all(|t| {
            let t = t.trim();
            let (negated, t) = t.strip_prefix('!').map_or((false, t), |r| (true, r));
            let x = t
                .strip_prefix("DEF(")
                .and_then(|r| r.strip_suffix(')'))
                .unwrap_or_else(|| panic!("an IF condition this reader does not know: {cond}"));
            defined(x) != negated
        })
    };
    // Per open IF: whether its enclosing code runs, whether an arm was
    // taken, whether the current arm runs.
    let mut stack: Vec<(bool, bool, bool)> = Vec::new();
    let live = |s: &[(bool, bool, bool)]| s.last().is_none_or(|t| t.2);
    // A line's code, its comment dropped.
    let code = |l: &str| l.split(';').next().unwrap_or("").trim().to_owned();
    for l in asm.lines().map(code) {
        let l = l.as_str();
        if let Some(x) = guard(l, "IF ") {
            let outer = live(&stack);
            let on = outer && holds(&x);
            stack.push((outer, on, on));
        } else if let Some(x) = guard(l, "ELIF ") {
            let top = stack.last_mut().expect("an IF before ELIF");
            let on = top.0 && !top.1 && holds(&x);
            top.1 |= on;
            top.2 = on;
        } else if l == "ELSE" {
            let top = stack.last_mut().expect("an IF before ELSE");
            top.2 = top.0 && !top.1;
            top.1 = true;
        } else if l == "ENDC" {
            stack.pop();
        } else if l == line && live(&stack) {
            return true;
        }
    }
    false
}

/// SCX and SCY on the ROM after each tick of `source`, beside the traced
/// camera's whole pixels: `(camera.x, camera.y, scx, scy)` per record.
fn scroll_trace(name: &str, source: &str, ticks: u32) -> Option<Vec<(i64, i64, i64, i64)>> {
    use ldh_ir::{Address, FieldSpec, FieldType, LayoutItem};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    use ldh_tables::Scalar;

    let bin = crate::support::gbcli()?;
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        Box::leak(format!("{name}.ldh").into_boxed_str()),
        source,
    )]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = crate::support::workdir("shadows", name);
    let rom = crate::built_roms::build(&bin, &work, name, &asm)?;
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let mut layout = ldh_lower::layout_map(&lir);
    for (field, at) in [("scy", 0xFF42), ("scx", 0xFF43)] {
        layout.items.insert(
            1,
            LayoutItem::Field {
                path: format!("vars.{field}"),
                spec: FieldSpec {
                    address: Address::absolute(at),
                    ty: FieldType::Scalar(Scalar::U8),
                    when: None,
                },
            },
        );
    }
    let plan = Plan::new(&layout, &symbols).unwrap();
    let input = ldh_ir::Input::from_json(&crate::rv114_probes::ticks(ticks)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let records = run_rom(&mut serve, &plan, &input).unwrap();
    Some(
        records
            .iter()
            .map(|r| {
                (
                    r.camera.x >> 8,
                    r.camera.y >> 8,
                    r.vars["scx"],
                    r.vars["scy"],
                )
            })
            .collect(),
    )
}

/// The camera moved in one scene, reset by the next scene's start, then
/// moved again there: SCX and SCY follow it through the scene change's
/// display-off tick (FlushPublished's ShadowsPublish) and the display-on
/// ticks (VBlank step 2's).
const SCENES: &str = r#"game CamScenes { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  camera = (40, 30)
  every frame {
    n += 1
    if n == 6 { goto B }
  }
}
scene B {
  every frame {
    n += 1
    if n == 14 { camera = (8, 4) }
  }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_scroll_follows_the_camera_across_a_scene_change() {
    let Some(trace) = scroll_trace("cam-scenes", SCENES, 24) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // Record k is read where tick k − 1's `wTicks` write ends it, before
    // that tick's frame is taken, so the registers hold the frame tick
    // k − 2 published: the camera of record k − 1.
    for k in 1..trace.len() {
        let (cx, cy, ..) = trace[k - 1];
        let (.., scx, scy) = trace[k];
        assert_eq!((scx, scy), (cx, cy), "record {k}: {trace:?}");
    }
    let cameras: Vec<_> = trace.iter().map(|t| (t.0, t.1)).collect();
    for want in [(40, 30), (0, 0), (8, 4)] {
        assert!(cameras.contains(&want), "{want:?} never shown: {trace:?}");
    }
}
