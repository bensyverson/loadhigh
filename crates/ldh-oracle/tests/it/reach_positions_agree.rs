//! From review rv182 of 381700ee (reach.rs reads every expression
//! position): locals bound before a wait and read after it in positions
//! stmt_roots newly reads (an `await`'s operands, a `text` speed, an `&`
//! place's index, a `for`'s computed bounds), built and compared with the
//! interpreter tick by tick.

use crate::rv114_probes::must_agree;
use crate::text_waits::input;

/// A fade's length, a `say`'s hole and speed, and a menu's `start` and a
/// `dialog`'s text, each from a local some wait separates from its use.
const AWAIT_LOCALS: &str = r#"game Rv182Await { target: dmg, edition: 1 }
var t: u8 = 0
var n: u8 = 0
var got: u8 = 9
scene S {
  messages rows 4 at row 14
  every frame { t += 1 }
  let k = t + 2
  let s = t * 3 + 1
  let a = t % 2
  wait 2
  n = 2
  await say "V"
  n = 3
  let c = await menu ["A", "B", "C"] start 1
  match c {
    .Pick(i) => { got = i }
    .Back => { got = 50 }
  }
  n = 4
  await dialog "D" choice ["Y", "N"]
  n = 5 + s
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_await_operands_from_locals_across_a_wait_agree() {
    must_agree(
        "rv182-await",
        AWAIT_LOCALS,
        &input(
            90,
            &[
                (30, &["a"]),
                (45, &["a"]),
                (55, &["down"]),
                (60, &["a"]),
                (75, &["a"]),
                (80, &["a"]),
            ],
        ),
    );
}

/// An `&` argument whose index is a local across a wait, an assigned
/// place's index likewise, a `text` speed, and a range `for` over computed
/// bounds.
const PLACES: &str = r#"game Rv182Places { target: dmg, edition: 1 }
var t: u8 = 0
var xs: u8[4] = [0, 0, 0, 0]
var sum: u8 = 0
var done: u8 = 0
proc bump(inout v: u8) { v += 5 }
scene S {
  every frame { t += 1 }
  let i = t % 4
  let j = (t + 1) % 4
  let lo = t % 2
  let hi = lo + 3
  let sp = t + 1
  wait 2
  xs[i] += 5
  xs[j] = 7
  text "Q{sp}" at (1, 1)
  for q in lo..hi {
    sum += xs[q % 4]
    wait 1
  }
  done = 1
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_place_indexes_and_for_bounds_from_locals_across_a_wait_agree() {
    must_agree("rv182-places", PLACES, &input(30, &[]));
}

/// D-HOLE-FORMAT's remedy for a row, `{r as u8:3}`, `{r as u8:03}` and
/// `{r as u8:+}`, beside a bare `{r}`: built and drawn as the interpreter
/// draws them.
const ROW_CAST: &str = r#"game Rv182RowCast { target: dmg, edition: 1 }
record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  RAT: 4
}
var t: u8 = 0
scene S {
  every frame { t += 1 }
  wait 1
  let r = if t > 0 { cs.RAT } else { cs.BAT }
  text "{r as u8:3}|{r}" at (0, 0)
  loop { yield }
}
start S
"#;

#[test]
fn a_rows_cast_hole_agrees() {
    must_agree("rv182-rowcast", ROW_CAST, &input(10, &[]));
}
