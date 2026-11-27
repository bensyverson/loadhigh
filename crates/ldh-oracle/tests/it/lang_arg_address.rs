//! Leaf dxb8Ne: a record at a computed index (`cells[i & 3]`) passed to a
//! `fn` or `proc` is passed by its address, as one at a fixed place is
//! (ldh-lower calls.rs ▸ store_args, K2), not copied twice (out of the
//! array through the cursor into temporaries, then into the frame's
//! parameter): the address is taken as the argument is evaluated, so a
//! later argument that sets the cursor again leaves it alone. The ROM
//! agrees with the interpreter tick by tick.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// Cells of 13 bytes (more than the 8 HRAM temporaries) read through a
/// parameter by one, two and nested routines, with a later argument that
/// is itself a call at a computed index into the same array.
const SOURCE: &str = r#"game ArgAddress { target: dmg, edition: 1 }
record Cell { v: u8[12], tag: u8 = 0 }
var cells: Cell[4]
var other: Cell
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var e: u8 = 0
fn sum(x: Cell) -> u8 { return x.v[3] +% x.v[11] +% x.tag }
fn pair(x: Cell, y: Cell) -> u8 { return x.v[0] +% y.v[1] +% x.tag }
fn deep(x: Cell, n: u8) -> u8 { return sum(x) +% n }
proc bump(inout x: Cell, y: Cell) {
  x.v[2] +%= y.v[5]
  x.tag +%= 1
}
scene S {
  every frame {
    cells[t & 3].v[t & 7] = t
    cells[(t + 1) & 3].v[11] = t +% 9
    cells[(t + 2) & 3].tag = t +% 3
    a = sum(cells[t & 3])
    b = pair(cells[t & 3], cells[(t + 1) & 3])
    c = pair(cells[(t + 2) & 3], cells[(t + 3) & 3])
    bump(&other, cells[(t + 3) & 3])
    d = deep(cells[(t + 1) & 3], pair(cells[t & 3], cells[(t + 2) & 3]))
    e = other.v[2] +% other.tag
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_record_at_a_computed_index_is_passed_without_a_copy_loop() {
    let asm = lowered("arg-address.ldh", SOURCE).expect("it emits").1;
    let code = &asm[asm.find("\nS0_B0:").expect("the first script")..];
    let code = &code[..code.find("\nSECTION").unwrap_or(code.len())];
    assert!(
        !code.contains("\tinc bc\n"),
        "a record argument is still copied by a loop"
    );
}

#[test]
fn records_at_computed_indexes_passed_by_address_agree_with_the_interpreter() {
    must_agree("arg-address", SOURCE, &ticks(14));
}
