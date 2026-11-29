//! `goto X seamless [fade N]` on the ROM (leaf HHg8Nu; 04 §7 ▸ Tile data
//! under `seamless`, and the seamless fade; project/design/patterns.md Errata 136
//! to 139): the screen stays on, the new scene's map draw is queued whole
//! as its first tick's group, exempt from tearing, and drains over as many
//! ticks as it takes; `loading` reads true until it has landed; a fade
//! steps the palettes out over N ticks, holds them blank while the scene
//! loads and steps them in over N more; and until the change is whole
//! another `goto` stops its trail and changes nothing. Each program is
//! built, run through gbcli and compared with the interpreter tick for
//! tick (ldh-interp change.rs is the reference). The stream set is empty
//! on both sides: the ROM loads every tile at power-on and the interpreter
//! streams none unless its host gives a placement (question 475).

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::lir::{ScriptOwner, Term};
use ldh_ir::{FadePhase, Input};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::cuts::{RBGP, lowered, register_trace};
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, gbcli, interpret, workdir};

/// A faded change with no map, as the music app makes them: the old
/// scene's handler runs on through the fade-out, and a `goto` there, one
/// in the new scene while it loads and fades in, and a second one in the
/// tick of the first change nothing; `loading` is read every tick; the
/// new scene's first tick writes a text (its group is the exempt one);
/// then an unfaded change back and a second fade.
const FADED: &str = r#"game SeamFade { target: dmg, edition: 1 }
var t: u8 = 0
var a_ticks: u8 = 0
var b_ticks: u8 = 0
var loads: u8 = 0
var seen: bool = false
var tries: u8 = 0
scene A {
  every frame {
    t += 1
    a_ticks += 1
    seen = loading
    if loading { loads += 1 }
    if t == 6 {
      tries += 1
      goto B
    }
  }
  text "AAA" at (1, 1)
  wait 3
  goto B seamless fade 4
}
scene B {
  every frame {
    t += 1
    b_ticks += 1
    seen = loading
    if loading { loads += 1 }
    if t == 9 || t == 12 {
      tries += 1
      goto A
    }
  }
  text "BEE" at (2, 2)
  wait 12
  goto A seamless
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_faded_seamless_goto_agrees_with_the_interpreter() {
    must_agree("seam-faded", FADED, &ticks(48));
}

/// The fade on the ROM, read from BGP: tick t's frame (record t + 1)
/// shows the shift the interpreter traces for tick t (04: after tick i
/// of the fade-out ⌊3i ÷ N⌋, 3 while `loading`, after tick j of the
/// fade-in 3 − ⌊3j ÷ N⌋; none, so unshifted, outside a change).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_fade_shows_the_traced_shifts_in_bgp() {
    let lir = lowered("seam-bgp", FADED);
    let n = 46;
    let Some(bgp) = register_trace("seam-bgp", &lir, RBGP, n + 1) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let parse = ldh_syntax::check("seam-bgp.ldh", FADED);
    let files = [parse];
    let checked = ldh_check::check(&files);
    let input = Input::from_json(&ticks(n)).unwrap();
    let shape = ldh_interp::TraceShape {
        stream: true,
        ..ldh_interp::TraceShape::default()
    };
    let records =
        ldh_interp::trace_shaped(&checked, &input, shape).expect("the interpreter runs it");
    let palette = [0xE4, 0x90, 0x40, 0x00];
    let mut faded = 0;
    for (t, r) in records.iter().enumerate().skip(1) {
        let fade = r.stream.as_ref().and_then(|s| s.fade);
        let shift = fade.map_or(0, |f| f.shifts);
        if fade.is_some_and(|f| f.phase != FadePhase::Blank) {
            faded += 1;
        }
        assert_eq!(
            bgp[t + 1],
            palette[usize::from(shift)],
            "tick {t}'s frame: {fade:?}; BGP {bgp:x?}"
        );
    }
    assert!(faded >= 16, "two fades of 4 out and 4 in: {faded}");
}

/// A tileset and maps: `small` for A, and `big`, a screen of 20 by 18
/// cells, for B, whose draw is 18 entries of 25 behind a header of 8, so
/// it drains over three ticks (04's own figure).
fn mapped() -> String {
    let row = |i: usize| -> String {
        (0..20)
            .map(|j| if (i + j).is_multiple_of(3) { '#' } else { '.' })
            .collect()
    };
    let big: Vec<String> = (0..18).map(row).collect();
    format!(
        r#"game SeamMap {{ target: dmg, edition: 1 }}
tiles tt (empty, wall)
map small cell 8 legend {{ '.': empty, '#': wall }} """
#..#
.##.
"""
map big cell 8 legend {{ '.': empty, '#': wall }} """
{}
"""
var n: u8 = 0
var loads: u8 = 0
var seen: bool = false
scene A {{
  map small
  every frame {{
    n += 1
    seen = loading
  }}
  wait 2
  goto B seamless
}}
scene B {{
  map big
  every frame {{
    n += 1
    seen = loading
    if loading {{ loads += 1 }}
  }}
  text "HELLO" at (1, 1)
  wait 10
  goto A seamless fade 2
}}
start A
"#,
        big.join("\n")
    )
}

/// An unfaded change to a screen-sized map, its draw queued behind the
/// old scene's last group and draining over three ticks with the first
/// tick's text behind it, then a faded change back to a small map.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_seamless_goto_to_a_mapped_scene_agrees_with_the_interpreter() {
    must_agree("seam-mapped", &mapped(), &ticks(40));
}

/// `cell 16` and `ram` maps draw by tile rows from the scene start's
/// cells (the shadow, freshly loaded), as the plain start does.
const CELL16: &str = r#"game SeamCell16 { target: dmg, edition: 1 }
tiles tt (empty, wall)
map wide cell 16 ram legend { '.': empty, '#': wall } """
#.#.#.#.#.
.#.#.#.#.#
##........
"""
var n: u8 = 0
var seen: bool = false
scene A {
  every frame { n += 1 }
  wait 1
  goto B seamless fade 3
}
scene B {
  map wide
  every frame {
    n += 1
    seen = loading
  }
  wait 9
  goto A seamless
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_seamless_goto_to_a_cell_16_ram_map_agrees_with_the_interpreter() {
    must_agree("seam-cell16", CELL16, &ticks(30));
}

/// An odd-width `cell 8` map: each row's entry is an odd number of bytes,
/// so the drain pops a pad byte the copier never stores, and the record's
/// end is the row plus that pad (seamless.asm ▸ SeamRow). Had the tail
/// stopped at the row, the next record would overwrite the padding.
const ODD: &str = r#"game SeamOdd { target: dmg, edition: 1 }
tiles tt (empty, wall)
map odd cell 8 legend { '.': empty, '#': wall } """
#.#.#.#.#.#
.#.#.#.#.#.
##........#
"""
var n: u8 = 0
var seen: bool = false
scene A {
  every frame { n += 1 }
  wait 1
  goto B seamless
}
scene B {
  map odd
  every frame {
    n += 1
    seen = loading
  }
  text "HI" at (0, 0)
  wait 6
  goto A seamless
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_seamless_draw_of_an_odd_row_agrees_with_the_interpreter() {
    must_agree("seam-odd", ODD, &ticks(30));
}

/// A scene's `voices` under `seamless`: a voice both scenes own keeps
/// sounding (04 §7a ▸ At a scene's start), where a plain start stops it.
const VOICES: &str = r"game SeamVoices { target: dmg, edition: 1 }
use std.sound
var n: u8 = 0
scene One {
  voices pulse1
  every frame {
    n +%= 1
    if n == 2 { sound.pulse(.one, sound.Tone(), sound.pitch(36)) }
    if n == 5 { goto Two seamless }
  }
  loop { yield }
}
scene Two {
  voices pulse1, pulse2
  every frame {
    n +%= 1
    if n == 9 { sound.pulse(.two, sound.Tone(), sound.pitch(40)) }
    if n == 12 { goto One seamless fade 2 }
    if n == 24 { goto Two }
  }
  loop { yield }
}
start One
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_seamless_start_keeps_a_voice_both_scenes_own_sounding() {
    must_agree("seam-voices", VOICES, &ticks(36));
}

/// Two scenes in banks of their own (06 ▸ Banking): the faded change
/// runs the old scene's code from its bank through the fade-out, and the
/// new scene's start maps the new one's.
const BANKED: &str = r"game SeamBanks { target: dmg, edition: 1 }
var i: u8 = 0
var beats: u8 = 0
var seen: bool = false
actor T 8x8 {
  every frame { beats += 1 }
}
scene One {
  spawn T()
  loop {
    i += 1
    seen = loading
    if i == 4 { goto Two seamless fade 3 }
    yield
  }
}
scene Two {
  spawn T()
  loop {
    i += 2
    seen = loading
    if i >= 30 {
      i = 0
      goto One seamless
    }
    yield
  }
}
start One
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_seamless_goto_agrees_with_the_interpreter() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("seam-banks", BANKED);
    let mut places = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        let place = match script.owner {
            ScriptOwner::Scene(0) => Place::Bank(2),
            ScriptOwner::Scene(_) => Place::Bank(5),
            ScriptOwner::Kind(_) => Place::Rom0,
        };
        places.insert(Unit::Script(s), place);
    }
    // The seamless gotos are in the scenes' banked scripts.
    let seamless = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter(|b| {
            matches!(
                b.term,
                Term::GotoScene {
                    seamless: Some(_),
                    ..
                }
            )
        })
        .count();
    assert_eq!(seamless, 2);
    let plan = BankPlan {
        scene_banks: vec![2, 5],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("seamless", "banked");
    let Some(rom) = build(&bin, &work, "seam-banks", &asm) else {
        return;
    };
    let layout = ldh_lower::layout_map(&p);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(&ticks(50)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some(("seam-banks", &rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: "seam-banks".into(),
        program: "seam-banks".into(),
        input,
        layout,
    };
    let v = compare(&interpret(&c, BANKED), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "nothing compared");
    assert!(v.agrees(), "seam-banks diverges:\n{v}");
}

/// A program with no seamless goto emits none of the change (its calls
/// are behind `IF DEF(SEAMLESS)`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_with_no_seamless_goto_emits_none_of_it() {
    let plain = FADED
        .replace("goto B seamless fade 4", "goto B")
        .replace("goto A seamless", "goto A")
        .replace("loading", "false");
    let asm = ldh_gb::emit(&lowered("unseamed", &plain)).expect("emits");
    for not in ["DEF SEAMLESS", "SeamTick:", "SeamDraw:", "wSeam"] {
        assert!(
            !asm.contains(not),
            "`{not}` in a program with no seamless goto"
        );
    }
}

/// Two plain gotos in one tick, in a program with no seamless one: the
/// first wins, as in the interpreter (patterns.md Errata 139; the ROM's
/// last store won, scene C here, before leaf HHg8Nu).
#[test]
fn the_first_goto_of_a_tick_wins() {
    must_agree(
        "two-gotos",
        r"game Two { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  every frame {
    n += 1
    if n == 3 { goto B }
  }
  every frame {
    if n == 3 { goto C }
  }
  loop { yield }
}
scene B { loop { yield } }
scene C { loop { yield } }
start A
",
        &ticks(8),
    );
}

/// A program whose only change is an unfaded `goto … seamless`, with no
/// fade anywhere: it builds (seamless.asm calls `FadeIn` only where a fade
/// is defined) and agrees.
const UNFADED_ONLY: &str = r#"game SeamUnfaded { target: dmg, edition: 1 }
tiles tt (empty, wall)
map small cell 8 legend { '.': empty, '#': wall } """
#..#
.##.
"""
var n: u8 = 0
scene A {
  every frame { n += 1 }
  wait 2
  goto B seamless
}
scene B {
  map small
  every frame { n += 1 }
  wait 3
  goto A seamless
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_unfaded_seamless_goto_alone_builds_and_agrees() {
    must_agree("seam-unfaded-only", UNFADED_ONLY, &ticks(16));
}
