//! Leaf BvPSPT: a scene union whose biggest arm would cross a page from
//! its 16-byte start starts on the next page (06 ▸ Memory layout ▸
//! Placement inside the scene union). The ROM and the interpreter agree
//! on such a scene's record: fields on both sides of where the page line
//! would have fallen, an array in it at constant indices at both ends,
//! an `inout` of a field, a `u16`, and a wait (a trail record at its
//! end).
//! `examples/rpg`'s `Overworld` (90 bytes from `$CEC0`) was the case.

use crate::rv114_probes::{must_agree, ticks};

const UNION: &str = r#"game UnionPages { target: dmg, edition: 1 }

record Pair { a: u8 = 0, b: u8 = 7 }

var pad: u8[145]
var got: u8 = 0
var got_b: u8 = 0
var got_tail: u16 = 0

proc bump(inout p: Pair) {
  p.b = p.b + 3
}

scene Big {
  head: u8 = 1
  cells: u8[80]
  pair: Pair
  tail: u16 = 500
  loop {
    cells[0] = head
    cells[79] = cells[0] + cells[40]
    cells[40] = head
    head = head + 1
    bump(&pair)
    tail = tail + 257
    got = cells[79]
    got_b = pair.b
    got_tail = tail
    wait 2
  }
}
start Big
"#;

#[test]
fn a_page_aligned_scene_union_agrees_with_the_interpreter() {
    // The probe is the case only while its union is realigned.
    let parses = vec![ldh_syntax::check("p.ldh", UNION)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"));
    let start = lir.memory.union_start;
    let big = lir.scenes.iter().find(|s| s.name == "Big").unwrap();
    assert!(
        start.is_multiple_of(256),
        "{start:#06x}: the union was not realigned"
    );
    assert!(big.record_size >= 90, "{} bytes", big.record_size);
    must_agree("union-pages", UNION, &ticks(12));
}
