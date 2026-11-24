//! A callable's static frame past a 256-byte page (Ben's ruling,
//! 2026-11-21, session 78; leaf Zu3wlV; 06 Revision 1305, patterns.md
//! Errata 418): the ROM and the interpreter agree where a `proc`'s and a
//! `task`'s frames cross the page line, with slots read and written on
//! both sides of it, a record passed by address from such a frame (its
//! fields past the boundary), an `&` of a field across it, and an array
//! in the frame walked at a computed index. The `task` takes a 498-byte
//! record by value, so its frame's locals start at the page line, and the
//! `proc` one of 509 bytes. `examples/rpg`'s `inn` (428 bytes) and
//! `victory` (437) are the shapes this unblocks.

use crate::rv114_probes::{must_agree, ticks};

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

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_frame_past_a_page_agrees_with_the_interpreter() {
    must_agree("frame-pages", PAGES, &ticks(8));
}

/// The same program with no optimization pass, so the arguments passed by
/// address stay `rarg` reads through their pointers (a pass may specialize
/// one to the place it points at): the carry into the high byte is the
/// emitter's `ind_hl` alone (ldh-gb's code.rs; 06 Revision 1305).
#[test]
fn a_frame_past_a_page_agrees_with_the_rom_built_with_no_passes() {
    use ldh_oracle::compare;

    use crate::built_roms::built_trace_with;
    use crate::support::{Case, interpret};

    let c = Case {
        name: "frame-pages".into(),
        program: "frame-pages".into(),
        input: ldh_ir::Input::from_json(&ticks(8)).unwrap(),
        layout: ldh_ir::Layout::default(),
    };
    let (records, scope, shaped) =
        match built_trace_with("frame-pages-none", &c, PAGES, &ldh_opt::Passes::none()) {
            Ok(Some(built)) => built,
            Ok(None) => return,
            Err(e) => panic!("frame-pages: {e}"),
        };
    let v = compare(&interpret(&shaped, PAGES), &records, &scope, "rom");
    assert!(v.fields > 0, "frame-pages: nothing compared");
    assert!(v.agrees(), "frame-pages, no passes:\n{v}");
}
