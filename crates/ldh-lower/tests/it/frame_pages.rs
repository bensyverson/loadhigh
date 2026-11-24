//! A callable's static frame may cross a 256-byte page (Ben's ruling,
//! 2026-11-21, session 78; leaf Zu3wlV; 06 Revision 1305, patterns.md
//! Errata 418). Before, a frame past one page was refused; now it is
//! placed page-aligned, its slots addressed by their full 16-bit `Abs`
//! addresses, and every pointer that holds the address of a place in it
//! is named in `Program::crossing` so `rarg` carries into the high byte.
//!
//! `PAGES` has a `proc` and a `task` whose frames pass a page: the `task`
//! takes a 498-byte record by value (its scratch slot) and the `proc` a
//! 509-byte one, and their locals land across the page line. Each takes a
//! record's address, an `&` field and an array's cursor from its own
//! crossing frame.

use ldh_ir::lir::{Arith, Op, Operand, Program};
use ldh_tables::Scalar;

use crate::support::lower_text;

const PAGES: &str = r#"game FramePages { target: dmg, edition: 1 }

record Pad { head: u8 = 5, body: u8[507], tail: u8 = 9 }
record Pad2 { head: u8 = 6, body: u8[496], tail: u8 = 8 }
record Pad3 { head: u8 = 7, body: u8[251], tail: u8 = 4 }
record Cell { hi: u8 = 0, lo: u8 = 0 }
record Wide { a: u8 = 1, gap: u8[10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], z: u16 = 99 }

var pad: Pad
var pad2: Pad2
var pad3: Pad3
var got_head: u8 = 0
var got_tail: u8 = 0
var got_elem: u8 = 0
var got_z: u16 = 0
var got_xor: u16 = 0
var got_gap: u16 = 0
var got_cell: u8 = 0
var got_sum: u8 = 0
var got_walk: u16 = 0
var got_arr: u8 = 0
var got_med: u8 = 0
var t: u8 = 0

fn far_read(w: Wide) -> u16 {
  return w.z + (w.gap[9] as u16)
}

proc far_xor(inout v: u16) {
  v = v ^ 0x5A5A
}

proc far_cell(cs: Cell[4], i: u8) -> u8 {
  return cs[i].lo + cs[3].hi
}

proc far_bytes(xs: u8[8], i: u8) -> u8 {
  return xs[i] + xs[7]
}

proc medium(pad: Pad3) {
  var arr: Cell[4] = [Cell(hi: 21, lo: 22), Cell(hi: 23, lo: 24), Cell(hi: 25, lo: 26), Cell(hi: 27, lo: 28)]
  got_med = arr[(t + 1) % 4].lo + arr[(t + 2) % 4].hi
  arr[(t + 3) % 4].hi = t
}

proc heavy(pad: Pad) {
  var bytes: u8[8] = [1, 2, 3, 4, 5, 6, 7, 8]
  var arr: Cell[4] = [Cell(hi: 1, lo: 2), Cell(hi: 3, lo: 4), Cell(hi: 5, lo: 6), Cell(hi: 7, lo: 8)]
  var w: Wide = Wide(a: 3, z: 500)
  got_head = pad.head
  got_tail = pad.tail
  got_elem = pad.body[506]
  got_cell = far_cell(arr, t % 4)
  got_sum = far_bytes(bytes, t % 8)
  got_arr = bytes[(t + 3) % 8]
  w.z +%= 1000
  got_xor = w.z
  got_gap = far_read(w)
}

task deep(pad: Pad2) {
  var w: Wide = Wide(a: 3, z: 500)
  var arr: Cell[4] = [Cell(hi: 11, lo: 12), Cell(hi: 13, lo: 14), Cell(hi: 15, lo: 16), Cell(hi: 17, lo: 18)]
  got_head = pad.head
  got_tail = pad.tail
  got_elem = pad.body[400]
  got_z = w.z
  far_xor(&w.z)
  got_xor = w.z
  got_gap = far_read(w)
  got_cell = far_cell(arr, t % 4)
  got_walk = 0
  for (i, c) in arr {
    if i == 0 { arr[2].hi +%= 1 }
    got_walk += (c.lo as u16) + (i as u16)
  }
  arr[(t + 1) % 4].lo = t
  got_sum = arr[(t + 2) % 4].lo + arr[(t + 3) % 4].hi
  t += 1
  yield
}

scene S {
  every frame {
    pad.body[506] = t +% 40
    pad2.body[400] = t +% 60
    medium(pad3)
    heavy(pad)
    await deep(pad2)
  }
  loop { yield }
}
start S
"#;

/// Every script's and routine's ops (a proc's body is in `routines`).
fn ops(p: &Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

#[test]
fn a_frame_past_a_page_is_placed_and_every_pointer_into_it_crosses() {
    let p = lower_text("frame-pages", PAGES).unwrap_or_else(|e| panic!("refused: {e}"));
    let frames: Vec<_> = p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wFr") || s.name.starts_with("wTask"))
        .collect();
    assert!(
        frames.len() >= 5,
        "the proc's, the fn's and the task's frames: {frames:#?}"
    );
    let big: Vec<_> = frames.iter().filter(|s| s.bytes > 256).collect();
    assert!(
        big.len() >= 3,
        "the proc's, the medium proc's and the task's frames: {big:#?}"
    );
    for f in &big {
        assert_eq!(
            f.address % 256,
            0,
            "{} at ${:04X} is not page-aligned",
            f.name,
            f.address
        );
    }
    let in_a_big_frame = |a: u16| {
        big.iter()
            .any(|f| a >= f.address && a < f.address + f.bytes)
    };
    // A record's address or an `&` field taken from a crossing frame.
    let mut pointers = 0;
    for op in ops(&p) {
        if let Op::Addr {
            dst,
            of: Operand::Abs { address, .. },
        } = op
            && in_a_big_frame(*address)
        {
            pointers += 1;
            assert!(
                p.crossing.contains(dst),
                "a pointer at ${dst:04X} into a crossing frame is not in {:?}",
                p.crossing
            );
        }
    }
    assert!(
        pointers >= 3,
        "{pointers} addresses taken from a crossing frame"
    );
    // A cursor computed from an address in a crossing frame carries too:
    // the sum that sets it, and the frame's own cursor when an array goes
    // by address, are in `crossing`.
    let (mut from_a_frame, mut from_a_pointer) = (0, 0);
    for op in ops(&p) {
        if let Op::Bin {
            op: Arith::Add,
            dst:
                Operand::Abs {
                    address: d,
                    ty: Scalar::U16,
                },
            a,
            ..
        } = op
        {
            let crosses = match a {
                Operand::Imm { value, .. } => {
                    // A record or a nested array cannot fit the page's last
                    // byte: an address there always has bytes past the line.
                    let at = u16::try_from(*value).unwrap_or(0);
                    let crosses = at & 0xFF == 0xFF && in_a_big_frame(at);
                    from_a_frame += usize::from(crosses);
                    crosses
                }
                Operand::Abs {
                    address: a,
                    ty: Scalar::U16,
                } => {
                    let carries = p.crossing.contains(a);
                    from_a_pointer += usize::from(carries);
                    carries
                }
                _ => false,
            };
            if crosses {
                assert!(
                    p.crossing.contains(d),
                    "a cursor at ${d:04X} summed from a crossing address is not in {:?}",
                    p.crossing
                );
            }
        }
    }
    assert!(
        from_a_frame > 0,
        "no cursor was set from a crossing frame's address"
    );
    assert!(
        from_a_pointer > 0,
        "no frame's cursor carried from its pointer: {:?}",
        p.crossing
    );
    // A two-byte slot lies across the page line itself: the emitter steps
    // it with `inc hl` (code.rs ▸ step_hl's `Abs` rule), and a store to
    // either half is an absolute store.
    assert!(
        ops(&p).any(|op| matches!(
            op,
            Op::Copy {
                src: Operand::Abs { address, ty },
                ..
            } if (address & 0xFF) + ty.bytes() as u16 > 0x100
        )),
        "no multi-byte `Abs` read crosses the page line"
    );
}

#[test]
fn a_program_of_small_frames_is_untouched() {
    let p = lower_text(
        "small",
        "game Small { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u16 = 2 }
var g: u8 = 0
var h: u8 = 0
proc bump(p: P, inout q: u8) {
  q +%= p.a
  g = p.b as u8
}
scene S {
  every frame { g += 1 }
  bump(P(a: 1, b: 2), &h)
  loop { yield }
}
start S
",
    )
    .unwrap_or_else(|e| panic!("refused: {e}"));
    let frames: Vec<_> = p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wFr"))
        .collect();
    assert!(!frames.is_empty(), "the proc's frame");
    for f in &frames {
        assert!(f.bytes < 256, "{} is {} bytes", f.name, f.bytes);
    }
    assert!(
        p.crossing.is_empty(),
        "a small frame names a crossing pointer: {:?}",
        p.crossing
    );
}
