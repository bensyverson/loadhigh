//! Arguments of a placed proc (ae7cd7aa) whose source a
//! handler its `emit` enters, or a spawned actor's default, writes while
//! the proc runs.

use crate::rv114_probes::{agrees_or_is_refused, ticks};

const LOWER: &str = "the backend does not lower";

/// An `inout` scalar, written through the parameter on both sides of an
/// `emit` whose handler writes the same `var`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_inout_scalar_written_by_the_emits_handler() {
    agrees_or_is_refused(
        "palias-inout-emit",
        r#"game T { target: dmg, edition: 1 }
var g: u8 = 0
var seen: u8 = 0
proc p(inout x: u8) {
  x += 1
  emit ping
  seen = x
  x += 1
}
scene S {
  on ping { g = 50 }
  p(&g)
  loop { yield }
}
start S
"#,
        &ticks(4),
        LOWER,
    );
}

/// An `inout` vector field of an actor, written by its own handler that
/// the proc's `emit` enters.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_inout_vector_written_by_the_emits_handler() {
    agrees_or_is_refused(
        "palias-inout-vec",
        r#"game T { target: dmg, edition: 1 }
var seen: px = 0
proc p(inout v: v2) {
  v.x += 1
  emit ping
  seen = v.x
  v.x += 1
}
actor A 8x8 {
  w: v2 = (0, 0)
  on ping { w = (40, 40) }
  p(&w)
  loop { yield }
}
scene S {
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(4),
        LOWER,
    );
}

/// A by-value scalar parameter read after an `emit` whose handler writes
/// the argument's `var`.
#[test]
fn by_value_scalar_after_emit() {
    agrees_or_is_refused(
        "palias-byval-emit",
        r#"game T { target: dmg, edition: 1 }
var g: u8 = 3
var seen: u8 = 0
proc p(x: u8) -> u8 {
  emit ping
  seen = x
  return x + 1
}
scene S {
  on ping { g = 50 }
  let r = p(g)
  g = r
  loop { yield }
}
start S
"#,
        &ticks(4),
        LOWER,
    );
}
