//! Leaf nKrsTG, the rest of Sokoban's forms, each compared with the
//! interpreter through gbcli: references to actors as their slot's
//! address (`none` 0) in frames, returned from a walk over a protocol,
//! read by `if let` and `!= none`, and passed to a protocol parameter;
//! `for p in Protocol`, `any` and `all` over a protocol and a pool; record
//! `==` and `!=`; a `Dir` times a scalar and a vector sum; a `u16` text
//! hole right-aligned by its format; and unsigned division. These were
//! built while building examples/sokoban/sokoban.ldh, which met them first; each
//! was green on its first run here, and a planted fault in each made it
//! diverge (patterns.md Errata 38 to 43).

use crate::rv114_probes::{must_agree, ticks};

const REFS: &str = r#"game Refs { target: dmg, edition: 1 }
use std.grid { Cell }
protocol Marked { cell: Cell }
protocol Stopper { cell: Cell }
record Pair { a: u8, b: u8 }
var found: u8 = 0
var none_seen: u8 = 0
var moved: u8 = 0
var any_m: bool = false
var all_m: bool = false
var all_pool: bool = false
var any_stop: bool = true
var same: bool = false
var differ: bool = false
var q: u16 = 0
var r: u8 = 0
var n: u16 = 7
actor Box: Marked 8x8 {
  cell: Cell = Cell(x: 0, y: 0)
}
actor Peg: Marked 8x8 {
  cell: Cell = Cell(x: 0, y: 0)
}
pool boxes: Box[3]
fn marked_at(c: Cell) -> Marked? {
  for m in Marked {
    if m.cell == c { return m }
  }
  return none
}
proc nudge(m: Marked, d: Dir) {
  m.pos += d * (2 as px)
  m.cell = Cell(x: m.cell.x + 1, y: m.cell.y)
}
proc probe(x: i8) {
  let hit = marked_at(Cell(x: x, y: 1))
  if hit != none { found += 1 } else { none_seen += 1 }
  if let h = hit {
    nudge(h, Dir.left)
    moved += 1
  }
}
scene S allow tear {
  k: i8 = 0
  spawn Peg(cell: Cell(x: 4, y: 1))
  spawn Box(cell: Cell(x: 1, y: 1)) in boxes
  spawn Box(cell: Cell(x: 2, y: 2)) in boxes
  every frame {
    probe(k)
    any_m = any(Marked, it.cell.y == 2)
    all_m = all(Marked, it.cell.y >= 1)
    all_pool = all(boxes, it.cell.x > 1)
    any_stop = any(Stopper, it.cell.x == 0)
    let p = Pair(a: k as u8, b: 3)
    same = p == Pair(a: 3, b: 3)
    differ = Pair(a: 1, b: k as u8) != Pair(a: 1, b: 2)
    q = n / 3
    r = (k as u8) % 3
    n += 113
    text "N{n:6}|{q}" at (0, 0)
    text "N{n:6}|{q:7}" at (0, 1)
    text "N{n:6}|{q:7}" at (0, 2)
    text "N{n:6}|{q:7}" at (0, 3)
    text "N{n:6}|{q:7}" at (0, 4)
    text "N{n:6}|{q:7}" at (0, 5)
    text "N{n:6}|{q:7}" at (0, 6)
    text "N{n:6}|{q:7}" at (0, 7)
    text "N{n:6}|{q:7}" at (0, 8)
    k += 1
    if k > 6 { k = 0 }
  }
  loop { yield }
}
start S
"#;

/// Probes of cells along row 1 each tick, so the walk over `Marked`
/// (a pool, then a single kind) finds a box, the peg or none; each found
/// actor nudged left through a protocol parameter; `any` and `all` over
/// the protocol, a pool and a protocol no kind conforms to; record
/// equality; a dividing `u16` and a remainder; and a right-aligned hole.
#[test]
fn references_walks_and_the_rest_agree_with_the_interpreter() {
    must_agree("refs", REFS, &ticks(30));
}
