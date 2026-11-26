//! Locals held in temporaries that are written later (review rv165 F1,
//! F5; ldh-lower written.rs): every path that binds into a scrutinee's
//! leaves copies a written local's, and a written local started from a
//! constant gets a place for that leaf, on the ROM as on the interpreter.

use crate::rv114_probes::{must_agree, ticks};

/// `guard let`'s binders live to the block's end, past a write to the
/// union local it tested (a script's `return` is not built, so the
/// `else` continues a loop; no wait, so the local stays in temporaries).
#[test]
fn a_guard_let_binder_outlives_a_write_to_its_local() {
    must_agree(
        "local-writes-guard",
        r#"game LocalGuard { target: dmg, edition: 1 }
union Mini { A, B(k: u8) }
var g: Mini = .B(k: 5)
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    g = .B(k: n)
    repeat 1 {
      var u: Mini = g
      guard let .B(k) = u else { continue }
      u = .B(k: 66)
      got = k
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}

/// A record local started from its defaults and written only inside a
/// nested block (an `&` argument of a local held in temporaries is not
/// built yet).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_local_written_in_a_nested_block() {
    must_agree(
        "local-writes-nested-block",
        r#"game LocalNestedBlock { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u8 = 2 }
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    var h = P()
    if n % 2 == 0 {
      h.a = n
    }
    got = h.a + h.b
  }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// A union local matched inside a nested match of the same local, the
/// inner arm overwriting it: each binder keeps the value it was bound to.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_matches_of_a_written_local_keep_their_binders() {
    must_agree(
        "local-writes-nested",
        r#"game LocalNested { target: dmg, edition: 1 }
union Two { P(a: u8, b: u8), Q(c: u8) }
var got: u16 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    var u: Two = .P(a: n, b: 3)
    match u {
      .P(a, b) => {
        if let .P(x, _) = u {
          u = .Q(c: 40)
          got = (a as u16) + (b as u16) + (x as u16)
        }
      }
      .Q(c) => { got = c as u16 }
    }
    if let .Q(c) = u { got +%= c as u16 }
  }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}
