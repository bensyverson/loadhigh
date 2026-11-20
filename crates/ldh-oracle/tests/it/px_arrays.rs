//! Review rv160 S2: ldh-gb's element offset (arrays.rs ▸ element) is a
//! shift, right for elements of 1, 2 or 4 bytes; a `px` is 3. A constant
//! table and a `var` array of `px`, each read and written at a computed
//! index, built through gbcli and compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const PX: &str = r"game PxArrays { target: dmg, edition: 1 }
let STEPS: px[4] = [1.5, 40.25, -3.75, 100]
var trail: px[3]
var i: u8 = 0
var step: px = 0
var prev: px = 0
scene S {
  every frame {
    step = STEPS[i % 4]
    trail[i % 3] = step + 1
    prev = trail[(i + 2) % 3]
    i +%= 1
  }
}
start S
";

#[test]
fn px_arrays_at_a_computed_index_agree() {
    must_agree("px-arrays", PX, &ticks(12));
}
