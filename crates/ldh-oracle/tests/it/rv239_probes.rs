//! Review rv239's probes of `fc87bde0` on the ROM.
//!
//! The author's own ROM probes (`rv238_probes.rs`) all take a guard's
//! `else` every time, so they compare the branch that leaves and never
//! the continuation that follows it; and none has a loop whose body never
//! falls out but whose `break`/`continue` still reaches what follows. Both
//! are paths the new rule can silently cut, which only a built ROM shows.

use crate::rv114_probes::{must_agree, ticks};

/// A union whose guard holds on even ticks and fails on odd ones: the
/// `else` leaves in every branch (and holds a dead tail after it), so the
/// guard's continuation runs on the ticks the guard holds and never
/// otherwise.
const TWO_WAYS: &str = r#"game Rv239Ways { target: dmg, edition: 1 }
union U { A(x: u8 = 4), B }
var u: U = U.B
var seen: u8 = 0
var t: u8 = 0
var k: u8 = 2

proc poke(p: U) {
  guard let .A(q) = p else {
    if k == 0 { return } else { return }
    seen = 9
  }
  seen = 2
}

scene S {
  every frame {
    if t % 2 == 0 { u = U.A(x: 1) } else { u = U.B }
    t += 1
  }
  loop {
    poke(u)
    yield
  }
}
start S
"#;

#[test]
fn a_guard_that_holds_runs_its_continuation_on_the_rom() {
    must_agree("rv239-two-ways", TWO_WAYS, &ticks(8));
}

/// Every pass of the `repeat` `continue`s and nothing falls out of its
/// body, so the body alone says the loop never ends; its head's count
/// says otherwise, and `seen = 7` must run — on the ROM too.
const REPEAT_CONTINUE: &str = r#"game Rv239Repeat { target: dmg, edition: 1 }
var seen: u8 = 0
var k: u8 = 0
scene S {
  repeat 2 {
    if k == 0 { continue } else { goto B }
  }
  seen = 7
  loop { yield }
}
scene B {
  seen = 40
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_repeat_all_of_whose_passes_continue_reaches_what_follows_it_on_the_rom() {
    must_agree("rv239-repeat-continue", REPEAT_CONTINUE, &ticks(5));
}

/// The same for a `for` over a folded range: `continue` every pass, then
/// the step and the head's test run and the exit is reached.
const RANGE_CONTINUE: &str = r#"game Rv239Range { target: dmg, edition: 1 }
var seen: u8 = 0
var k: u8 = 0
scene S {
  for i in 0..2 {
    if k == 0 { continue } else { goto B }
  }
  seen = 7
  loop { yield }
}
scene B {
  seen = 40
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_range_all_of_whose_passes_continue_reaches_what_follows_it_on_the_rom() {
    must_agree("rv239-range-continue", RANGE_CONTINUE, &ticks(5));
}

/// A value past offset 255 of a crossing frame, read and written through a
/// pointer: `rarg`'s `k > 255` path (the offset's high byte by `adc`) and
/// the second byte's step (`inc hl`). The author's frame probe reads
/// `pad.tail`, a `u8` at 508, and a `w.z` at 11; neither joins a >255
/// offset to a two-byte value, whose bytes must both carry.
const FAR: &str = r#"game Rv239Far { target: dmg, edition: 1 }
record Wide2 { pad: u8[508], z: u16 = 3 }
var src: Wide2
var got: u16 = 0
var done: u8 = 0

proc poke(inout w: Wide2) {
  w.z = 700
}

task deep(w: Wide2) {
  var mine: Wide2 = w
  got = w.z
  yield
  poke(&mine)
  got = got + mine.z
  done = 1
  yield
}

scene S {
  every frame {
    src.z +%= 1
    await deep(src)
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_two_byte_value_past_255_in_a_crossing_frame_agrees_with_the_interpreter() {
    must_agree("rv239-far-offset", FAR, &ticks(8));
}

/// The same with no pass: the argument stays a `rarg` read through the
/// frame's pointer rather than a place the optimizer specializes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_two_byte_value_past_255_in_a_crossing_frame_agrees_with_no_passes() {
    use ldh_oracle::compare;

    use crate::built_roms::built_trace_with;
    use crate::support::{Case, interpret};

    let c = Case {
        name: "rv239-far-offset".into(),
        program: "rv239-far-offset".into(),
        input: ldh_ir::Input::from_json(&ticks(8)).unwrap(),
        layout: ldh_ir::Layout::default(),
    };
    let (records, scope, shaped) =
        match built_trace_with("rv239-far-offset-none", &c, FAR, &ldh_opt::Passes::none()) {
            Ok(Some(built)) => built,
            Ok(None) => return,
            Err(e) => panic!("rv239-far-offset: {e}"),
        };
    let v = compare(&interpret(&shaped, FAR), &records, &scope, "rom");
    assert!(v.fields > 0, "rv239-far-offset: nothing compared");
    assert!(v.agrees(), "rv239-far-offset, no passes:\n{v}");
}
