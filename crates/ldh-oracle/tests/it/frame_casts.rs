//! A sprite's frame cast to and from an integer (Ben's ruling, 2026-11-24;
//! 03 ▸ Tile kinds and frames, Revision 1900): the ROM and the interpreter
//! agree on `k as hero` and `frame as u8` for every integer width, in an
//! actor's `frame`, a `var` and a parameter. A `k` past the frames is the
//! interpreter's debug check (the stop an array index past its length is);
//! the ROM, which makes no debug checks, agrees up to the stop and runs on
//! with the low byte as the frame.

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, rom_records, ticks};

/// An actor of sprite `hero` (frames 0 to 2) showing `k as hero` while the
/// scene counts `k` from `FROM` up by one a tick, `wide` and `signed`
/// following it, and the casts back read into vars.
fn program(from: u8) -> String {
    format!(
        "game FrameCasts {{ target: dmg, edition: 1 }}
sprite hero 8x8 (a, b, c)
var k: u8 = {from}
var wide: u16 = {from}
var signed: i8 = {from}
var f: hero = hero.a
var shown: u8 = 9
var passed: u8 = 9
var kept: u16 = 9
proc index(g: hero) -> u8 {{
  return g as u8
}}
actor H 8x8 sprite hero {{
  every frame {{
    frame = k as hero
    shown = frame as u8
  }}
}}
scene S {{
  spawn H(pos: (8, 8))
  every frame {{
    f = wide as hero
    passed = index(f)
    kept = (signed as hero) as u16
    k += 1
    wide += 1
    signed += 1
  }}
  loop {{ yield }}
}}
start S
"
    )
}

/// The cheapest full-path test of the module: in-range casts agree.
#[test]
fn frame_casts_agree_with_the_interpreter() {
    let src = program(0).replace("k += 1\n", "if k == 2 { k = 0 } else { k += 1 }\n");
    let src = src
        .replace("wide += 1", "if wide == 2 { wide = 0 } else { wide += 1 }")
        .replace(
            "signed += 1",
            "if signed == 2 { signed = 0 } else { signed += 1 }",
        );
    must_agree("frame-casts", &src, &ticks(8));
}

/// `hero` has three frames: counting from 0 the interpreter stops in the
/// tick `k` reaches 3, and the ROM agrees on every tick before it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_frame_past_the_count_agrees_to_the_stop_and_the_rom_runs_on() {
    let source = program(0);
    let parses = vec![ldh_syntax::check("frame-stop.ldh", &source)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let input = |n| Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let e = ldh_interp::trace(&checked, &input(8)).expect_err("a frame past the count stops");
    let stop = e.debug_check().expect("a debug check");
    assert!(
        matches!(stop, ldh_interp::DebugCheck::Bounds { index: 3, len: 3 }),
        "{stop:?}"
    );
    let before = (1..=8)
        .rev()
        .find(|n| ldh_interp::trace(&checked, &input(*n)).is_ok())
        .expect("ticks before the stop run");
    assert!(before >= 2, "{before}");
    must_agree("frame-stop", &source, &ticks(before));
    let Some(records) = rom_records("frame-stop-on", &source, &ticks(8)) else {
        return;
    };
    let last = records.last().expect("eight ticks");
    assert_eq!(last.tick, 8, "{last:?}");
    let shown = last.vars["shown"];
    assert!((3..=8).contains(&shown), "the ROM did not run on: {last:?}");
}

/// A frame is matched by its index, `match f as u8` (a frame takes no member
/// arm, leaf Nud4Sx): the arms run the same on the ROM and the interpreter.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_frame_matched_by_its_index_agrees() {
    let src = "game FrameMatch { target: dmg, edition: 1 }
sprite hero 8x8 (a, b, c)
var k: u8 = 0
var f: hero = hero.a
var n: u8 = 9
scene S {
  every frame {
    f = k as hero
    match f as u8 {
      0 => { n = 10 }
      1 => { n = 11 }
      _ => { n = 12 }
    }
    if k == 2 { k = 0 } else { k += 1 }
  }
  loop { yield }
}
start S
";
    must_agree("frame-match", src, &ticks(8));
}
