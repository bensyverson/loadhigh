//! A literal-only local's type at run time (03 ▸ Inference): "Compound
//! assignment never changes the inferred type: `var x = 0; x -= 1` is a
//! wrapping `u8`." The interpreter keeps such a local as an exact literal
//! (stmts.rs ▸ local_value: "a literal stays a literal: the checker does
//! not record a literal-only local's type at its declaration"), so its
//! compound arithmetic folds exactly and never wraps.

use super::{records, var};

/// `var k = 200; k += 100` is a `u8` (03 ▸ Inference: 200 fits, and a
/// compound assignment does not promote), so `k` wraps to 44 and `k / 2`
/// is 22. `var x = 0; x -= 1` is a wrapping `u8`, 255, so `x / 2` is 127.
/// Today the interpreter gives 150 and 0: 300 and -1, halved, then stored.
#[test]
#[ignore = "rv28 F4: a literal-only local's compound arithmetic is exact, not in its inferred type, so it never wraps"]
fn a_literal_only_locals_compound_assignment_wraps_in_its_type() {
    let src = "var w: u8 = 0
var z: u8 = 0
scene S {
  var k = 200
  k += 100
  w = k / 2
  var x = 0
  x -= 1
  z = x / 2
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "w"), var(&r, "z")), (vec![22], vec![127]));
}

/// The same local compared after the wrap: `k` is 44, so `k > 255` is
/// false and `k < 50` true.
#[test]
#[ignore = "rv28 F4: a literal-only local compares as its exact literal after a compound assignment that should have wrapped"]
fn a_literal_only_local_compares_as_its_wrapped_value() {
    let src = "var big: bool = false
var small: bool = false
scene S {
  var k = 200
  k += 100
  big = k > 255
  small = k < 50
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "big"), var(&r, "small")), (vec![0], vec![1]));
}
