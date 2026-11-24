//! `cut [fade N] { body }` on the ROM (project/2026-11-19-cut-on-the-rom.md;
//! 04 §7 ▸ `cut`): the palette shadows and the fade step (leaf wvFel9,
//! patterns.md Errata 81), read from BGP on the ROM, since the trace holds
//! no palette.

use ldh_ir::lir::{Fading, Op, Program, Term};

use crate::rv114_probes::{must_agree, ticks};

/// What `name` lowers to, optimized as `ldh build` does.
pub(crate) fn lowered(name: &str, source: &str) -> Program {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        Box::leak(format!("{name}.ldh").into_boxed_str()),
        source,
    )]));
    let checked = ldh_check::check(parses);
    crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"))
}

/// Register `at` on the ROM in each of `n` records of `lir`'s run, or
/// None with no gbcli or RGBDS. Record k is read where tick k's
/// `wTicks` write ends it (it shows what tick k wrote), before
/// that tick's frame is taken, so the register holds tick k − 1's frame.
/// A cut's window is the exception: the armed tick's frame-take is the
/// window's FlushPublished, which runs the body first, so the register
/// at the next stop already holds the body's write with no VBlank of
/// lag (rv220_probes.rs ▸ `a_write_inside_a_cut_body_agrees`).
pub(crate) fn register_trace(name: &str, lir: &Program, at: u16, n: u32) -> Option<Vec<i64>> {
    use ldh_ir::{Address, FieldSpec, FieldType, LayoutItem};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    use ldh_tables::Scalar;

    let bin = crate::support::gbcli()?;
    let asm = ldh_gb::emit(lir).expect("emits");
    let work = crate::support::workdir("cuts", name);
    let rom = crate::built_roms::build(&bin, &work, name, &asm)?;
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let mut layout = ldh_lower::layout_map(lir);
    layout.items.insert(
        1,
        LayoutItem::Field {
            path: "vars.reg".into(),
            spec: FieldSpec {
                address: Address::absolute(at),
                ty: FieldType::Scalar(Scalar::U8),
                when: None,
            },
        },
    );
    let plan = Plan::new(&layout, &symbols).unwrap();
    let input = ldh_ir::Input::from_json(&ticks(n)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let records = run_rom(&mut serve, &plan, &input).unwrap();
    Some(records.iter().map(|r| r.vars["reg"]).collect())
}

pub(crate) const RBGP: u16 = 0xFF47;

const WAITS: &str = r#"game Faded { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  text "HI" at (1, 1)
  wait 8
  loop {
    n += 1
    yield
  }
}
start S
"#;

/// The fade step by itself: `Op::Fade` put by hand into the scene's
/// first block (tick 0) and the block after its `wait 8` (tick 8), as
/// the cut's lowering puts it. After the i-th tick of a fade of N the
/// shift is ⌊3i ÷ N⌋ out, 3 − ⌊3i ÷ N⌋ in, and BGP shows $E4 lightened
/// by it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_fade_step_shifts_the_background_palette_by_the_seamless_levels() {
    let mut lir = lowered("faded", WAITS);
    let script = lir
        .scripts
        .iter_mut()
        .find(|s| s.name.ends_with("main"))
        .expect("the scene's main");
    let entry = script.entry;
    let resume = script
        .blocks
        .iter()
        .find_map(|b| match b.term {
            Term::WaitTicks { n: 8, resume } => Some(resume),
            _ => None,
        })
        .expect("the wait 8");
    script.blocks[entry].ops.insert(
        0,
        Op::Fade {
            way: Fading::Out,
            n: 5,
        },
    );
    script.blocks[resume].ops.insert(
        0,
        Op::Fade {
            way: Fading::In,
            n: 2,
        },
    );
    let Some(bgp) = register_trace("faded", &lir, RBGP, 14) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // Tick t's frame, at record t + 1: tick 0 unshifted; ticks 1 to 5 the
    // fade out of 5 (levels 0, 1, 1, 2, 3); ticks 6 to 8 blank; ticks 9
    // and 10 the fade in of 2 (shifts 2, 0); then unshifted.
    let want: Vec<i64> = vec![
        0xE4, 0xE4, 0x90, 0x90, 0x40, 0x00, 0x00, 0x00, 0x00, 0x40, 0xE4, 0xE4,
    ];
    assert_eq!(bgp[1..13].to_vec(), want, "{bgp:x?}");
}

/// A program with no fade emits none of it (the hardware layer's calls
/// are behind `IF DEF(FADE)`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_with_no_fade_emits_no_fade_step() {
    let asm = ldh_gb::emit(&lowered("unfaded", WAITS)).expect("emits");
    for not in ["DEF FADE", "SECTION \"fade.asm", "FadeStep:"] {
        assert!(!asm.contains(not), "`{not}` in a program with no fade");
    }
}

/// A standalone `await fade` is built (leaf Pv5aGz, text_waits.rs), but
/// only of a count known at compile time; a computed one is refused by
/// name. (It was refused whole: no built-in wait was lowered.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_standalone_fade_of_a_computed_count_is_refused_by_name() {
    let source = r#"game Fades { target: dmg, edition: 1 }
var n: u8 = 8
scene S {
  text "HI" at (1, 1)
  await fade out n
}
start S
"#;
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("fades.ldh", source)]));
    let checked = ldh_check::check(parses);
    let e = ldh_lower::lower(&checked).expect_err("refused").to_string();
    assert!(e.contains("`await fade` of a computed"), "{e}");
}

// The cut on the ROM against the interpreter (leaves kbgTrL and qSWJH8,
// patterns.md Errata 82 to 84): each program builds and its trace agrees
// tick for tick.

/// A bare cut in a scene, its body writing fields and drawing text: the
/// others (an `every frame` handler and an actor) freeze in the tick it
/// is reached and run again in the next, from the start of its phase 3.
const BARE: &str = r#"game CutBare { target: dmg, edition: 1 }
var n: u8 = 0
var c: u8 = 0
var d: u8 = 0
var after: u8 = 0
actor Ticker 8x8 {
  every frame { d += 1 }
}
scene S {
  text "HI" at (1, 1)
  every frame { c += 1 }
  spawn Ticker()
  wait 2
  cut {
    n = c + 7
    text "BODY" at (2, 3)
  }
  after = n + 1
  wait 3
  cut { n += 1 }
  wait 99
}
start S
"#;

#[test]
fn cut_bare_in_a_scene_runs_its_body_between_ticks() {
    must_agree("cut-bare", BARE, &ticks(14));
}

/// `cut fade 4` in an actor of a pool, a slot walked before it running
/// all along: its turn in the tick the cutter resumes in comes before
/// the cutter's, so it runs there only if the lift is at the start of
/// phase 3 (review rv97 F2).
const POOLED: &str = r#"game CutPooled { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u8 = 0
var ran: u8 = 0
actor A 8x8 {
  k: u8 = 0
  every frame {
    ran += 1
    seen = n
  }
  if k == 1 {
    wait 2
    cut fade 4 { n = ran }
    n += 100
  }
  loop { yield }
}
pool as_: A[2]
scene S {
  text "HI" at (1, 1)
  spawn A() in as_
  spawn A(k: 1) in as_
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_fade_in_a_pooled_actor_lifts_at_the_start_of_phase_3() {
    must_agree("cut-pooled", POOLED, &ticks(16));
}

/// `cut fade 16 { goto Play }`, the scroller's shape: the new scene's
/// first tick runs with the display off, then every owner is frozen for
/// 16 ticks.
const GOTO: &str = r#"game CutGoto { target: dmg, edition: 1 }
var b: u8 = 0
var a: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  every frame { a += 1 }
  wait 2
  cut fade 16 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every frame { b += 1 }
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_fade_with_a_goto_hands_the_fade_in_to_the_new_scene() {
    must_agree("cut-goto", GOTO, &ticks(60));
}

/// A cut in a program with sound: the timer paces the sound while the
/// LCD is off, and the trace still agrees.
const SOUND: &str = r#"game CutSound { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
var n: u8 = 0
scene S {
  text "HI" at (1, 1)
  every 3 { play blip }
  wait 4
  cut fade 2 { n = 1 }
  wait 99
}
start S
"#;

/// The Hero's respawn cut (examples/scroller/scroller.ldh): an actor's `cut fade
/// 16` whose body moves it and the camera, over a 64 × 64 streamed map;
/// and before it a camera jump far across both axes in a bare cut's armed
/// tick, more lines than the write queue holds (review rv149: StreamStep
/// queued them whole with the LCD still on, where QReserve cannot land a
/// full queue; now the armed tick is budgeted and CutBetween lands what
/// it leaves due before the body). After 5 ticks and after 26 the ROM's
/// map is read before each body, past those lines (leaf 8zxx6Z).
const RESPAWN: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera = (128, 0)
  cut { n = 1 }
  wait 4
  cut fade 16 {
    pos = (40, 40)
    camera.x = pos.x + 24
    camera.y = 8
  }
  n = 2
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_respawn_moves_the_camera_over_a_streamed_map() {
    let src = crate::streamer::program(64, 64, "", RESPAWN);
    crate::streamer::streams_as_the_interpreter(
        "cut-respawn",
        &src,
        44,
        &crate::streamer::every(5, 44, &[4, 9, 25, 26]),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_in_a_program_with_sound_agrees() {
    must_agree("cut-sound", SOUND, &ticks(16));
}

/// A bare cut reached in the scene's first tick, which runs with the
/// display off: its body, which jumps the camera eight columns, runs
/// right after that tick's `wTicks` write (patterns.md Errata 87), so
/// the ROM's map is read before it to hold what the interpreter's does
/// after one tick (leaf 8zxx6Z).
const FIRST_TICK_CUT: &str = r#"var n: u8 = 0
scene Level {
  map big
  cut { camera = (64, 0) }
  n = 1
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_scenes_first_tick_streams_as_the_interpreter() {
    let src = crate::streamer::program(64, 64, "", FIRST_TICK_CUT);
    crate::streamer::streams_as_the_interpreter("cut-first", &src, 6, &[1, 2, 3]);
}
