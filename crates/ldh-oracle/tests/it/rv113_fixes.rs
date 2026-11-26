//! The places review rv113's fixes reach beyond its probes (leaf 37VvNc),
//! each built through gbcli and compared with the interpreter as the
//! probes are: temporaries counted in bytes, a `let` kept across an `emit`
//! in a `for` body and at two bytes, and a slot group that only some
//! scenes hold, compared only there.

use crate::rv113_probes::{PRESS_A, TEN, must_agree};

/// A `u16` temporary takes two bytes: the `let` after it starts past both,
/// so `x`'s high byte survives `y`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_two_byte_local_keeps_its_high_byte_beside_a_later_local() {
    must_agree(
        "t16",
        r"game T16 { target: dmg, edition: 1 }
var big: u16 = 300
var v: u8 = 5
var w: u16 = 0
var u: u8 = 0
scene S {
  every frame {
    let x = big
    let y = v + 1
    w = x
    u = y
  }
  loop { yield }
}
start S
",
        TEN,
    );
}

/// A two-byte `let` across an `emit` whose handler uses the temporaries.
#[test]
fn a_two_byte_local_survives_an_emit() {
    must_agree(
        "let16emit",
        r"game Let16Emit { target: dmg, edition: 1 }
var big: u16 = 300
var v: u8 = 5
var w: u16 = 0
var z: u8 = 0
var q: u8 = 0
actor A 8x8 {
  on ping { z = ((v + 2) + 1) + 3 }
}
scene S {
  every frame {
    let x = big
    let n = v + 1
    emit ping
    w = x
    q = n
  }
  spawn A
  loop { yield }
}
start S
",
        TEN,
    );
}

/// In a `for` body the saved base sits under the temporaries kept across
/// an `emit`: the owner's field read after it still reads the owner.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_local_survives_an_emit_in_a_for_body() {
    must_agree(
        "letfor",
        r"game LetFor { target: dmg, edition: 1 }
var v: u8 = 5
var w: u8 = 0
var y: u8 = 0
var z: u8 = 0
actor A 8x8 {
  k: u8 = 3
  on ping { z = (v + 2) + 1 }
  on press a {
    let n = k + 1
    for b in bs {
      emit ping
      w = n + b.q
      y = k
    }
  }
}
actor B 8x8 {
  q: u8 = 2
}
pool bs: B[2]
scene S {
  spawn A
  spawn B in bs
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// A pool two of three scenes hold: in the third, its slots' bytes are the
/// third's (here, what the first left there), so its actors and its count
/// are compared only in the scenes that hold it; back in one of those,
/// the scene change has cleared them again.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_group_of_two_of_three_scenes_is_compared_only_in_them() {
    must_agree(
        "threescenes",
        r"game Three { target: dmg, edition: 1 }
actor M 8x8 { id: u8 = 7 }
pool ms: M[2]
scene A {
  spawn M in ms
  wait 3
  goto C
}
scene B {
  spawn M in ms
  loop { yield }
}
scene C {
  wait 3
  goto B
}
start A
",
        r#"{"ticks": 14, "keys": [], "pokes": []}"#,
    );
}
