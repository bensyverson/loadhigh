//! Probes of rv28 F3's fix (stmts.rs ▸ compound → arith::operate): every
//! compound operator on a literal-only local, here with a literal right
//! operand, which rv28_fixes/compound.rs did not try for `+|=` and `-|=`.

use super::{outcome, records, var};

/// rv29 F8: a saturating operator with no typed operand is Unsupported
/// (arith.rs ▸ saturate → typed_pair: "operands that are not numbers"),
/// so `var m = 250` then `m +|= 10` stops the run, and so does `250 +| 10`
/// stored in a `u8`; `ldh check` accepts both. Claim (3) of leaf TYlzXN
/// ("`+|=`, `-|=` run") holds only with a typed right operand. 04 ▸ 6
/// saturates "at the type's bounds"; into a `u8` place `250 +| 10` is 255.
/// What the local's own result is waits on rv28 F4 (leaf r1IqLV), so only
/// that it runs is asserted for it.
#[test]
#[ignore = "rv29 F8: `+|`/`-|` on literals alone (and `+|=` on a literal-only local) is Unsupported"]
fn saturating_operators_on_literals_alone_run() {
    let local = "var r: u8 = 0
scene S {
  var m = 250
  m +|= 10
  r = m
  loop { yield }
}
start S
";
    let out = outcome(local, 1, &[]);
    assert!(out.is_ok(), "{out:?}");
    let binary = "var r: u8 = 0
var q: u8 = 9
scene S {
  r = 250 +| 10
  q = 2 -| 3
  loop { yield }
}
start S
";
    let r = records(binary, 1, &[]);
    assert_eq!((var(&r, "r"), var(&r, "q")), (vec![255], vec![0]));
}

/// Sound: a shifted literal compound-assigned into a typed place takes the
/// place's type: `y += (1 << c) >> 4` adds 0 to a `u8`, 16 to a `u16`.
#[test]
fn a_shifted_literal_as_a_compound_operand_takes_the_places_type() {
    let src = "var c: u8 = 8
var y: u8 = 1
var w: u16 = 1
scene S {
  y += (1 << c) >> 4
  w += (1 << c) >> 4
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "w")), (vec![1], vec![17]));
}
