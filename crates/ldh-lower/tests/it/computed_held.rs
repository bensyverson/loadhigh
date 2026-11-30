//! Issue d6NIW9: the computed indexes into an array no place holds that are
//! still refused by name (patterns.md Errata 490). A local asked for
//! storage and given none must be refused, not built with the first pass's
//! stand-in addresses.

use crate::support::lower_text;

#[track_caller]
fn refused(name: &str, text: &str) {
    let e = lower_text(name, text).expect_err(name).to_string();
    assert!(
        e.contains("a computed index into an array held this way"),
        "{name}: {e}"
    );
}

/// A reference kept past a tick makes every reference a checked one, and an
/// array of those has no layout to keep.
#[test]
fn a_local_array_of_checked_references_is_refused_by_name() {
    refused(
        "ch-refs",
        r"game ChRefs { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
var last: C? = none
actor C 8x8 {
  loop { yield }
}
pool ps: C[3]
scene S {
  spawn C() in ps
  every frame {
    last = ps.first
    if let k = ps[1] { kill k }
    var rs: C?[2] = [ps.first, ps[1]]
    if rs[n % 2] != none { seen +%= 1 }
    n +%= 1
  }
  loop { yield }
}
start S
",
    );
}

/// A literal indexed in place has no local to give storage.
#[test]
fn a_literal_at_a_computed_index_is_refused_by_name() {
    refused(
        "ch-literal",
        r"game ChLiteral { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
scene S {
  every frame {
    seen +%= [5, 6, 7][n % 3] as u16
    n +%= 1
  }
  loop { yield }
}
start S
",
    );
}
