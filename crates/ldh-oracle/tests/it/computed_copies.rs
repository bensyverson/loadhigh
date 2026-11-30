//! Leaf eG1xAn (patterns.md Errata 465): a record, vector or array below a
//! computed index is copied into a new place where it lies, not through
//! temporaries. Every such place, with indexes that read the value cursor
//! themselves and a cursor used again before the copied place is read,
//! built and run against the interpreter.

use crate::rv114_probes::{must_agree, ticks};

/// Declarations (a record, a field, a 2D array's row, a table's row), a
/// `return`, a payload, a ring's item, a walk's copy and a local kept
/// across a wait, each from a computed index, one index reading the array
/// it indexes and one a `fn` that reads it.
const SHAPES: &str = r"game ComputedCopies { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 1 }
record Part { trick: u8 = 0, next: u8 = 0, steps: Step[6] }
record Pattern { parts: Part[3] }
record Foe { hp: u16, at: v2 }
table foes: Foe (hp, at) {
  A: 5 (1, 2)
  B: 900 (3, 4)
  C: 77 (5, 6)
}
event told(what: Part)
var patterns: Pattern[2]
var grid: u8[3][8]
var q: ring<Part, 3>
var got: u16 = 0
var sums: u16 = 0
var told_sum: u16 = 0
var walked: u16 = 0
var kept: u16 = 0
var rows: u16 = 0
var k: u8 = 0
var s: u8 = 0
var row: foes.Row = foes.A
proc fill() {
  for p in 0..2 {
    for j in 0..3 {
      patterns[p].parts[j].trick = p * 100 + j * 7 + 1
      patterns[p].parts[j].next = (j + 1 + p) % 3
      for n in 0..6 {
        patterns[p].parts[j].steps[n] = Step(note: p * 50 + j * 10 + n, len: n + j)
      }
    }
  }
  for r in 0..3 {
    for c in 0..8 { grid[r][c] = r * 20 + c }
  }
}
fn pick(x: u8) -> u8 {
  return patterns[1].parts[x].next
}
fn part_of(p: u8, j: u8) -> Part {
  return patterns[p].parts[pick(j)]
}
fn foe_hp(r: foes.Row) -> u16 {
  var f: Foe = foes[r]
  return f.hp + (f.at.x as u16) + (f.at.y as u16)
}
proc declare(j: u8) {
  var pt = patterns[s].parts[patterns[s].parts[j].next]
  let other = patterns[1].parts[pick(j)]
  var steps = patterns[s].parts[j].steps
  let gline = grid[pick(j)]
  got +%= pt.trick as u16 + other.trick as u16 + steps[5].note as u16 + gline[7] as u16
  patterns[s].parts[j].trick +%= 1
  patterns[s].parts[pt.next].steps[0].note +%= 3
  let again = patterns[1 - s].parts[j]
  sums +%= pt.trick as u16 + pt.steps[5].len as u16 + pt.steps[0].note as u16 + again.trick as u16
}
proc spread(j: u8) {
  emit told(patterns[s].parts[pick(j)])
  q.push(patterns[s].parts[j])
  let popped = q.pop() else { return }
  let p = part_of(1 - s, j)
  got +%= popped.trick as u16 + p.trick as u16 + p.steps[3].note as u16
}
actor Walker 8x8 {
  mine: Step[4]
  n: u8 = 0
  sum: u16 = 0
  loop {
    mine[n % 4] = Step(note: n +% 9, len: n % 5)
    let st = mine[(n +% 3) % 4]
    let part = patterns[1].parts[n % 3]
    wait 1
    sum +%= st.note as u16 + st.len as u16 + part.trick as u16 + part.steps[2].note as u16
    n +%= 1
  }
}
scene S {
  fill()
  spawn Walker()
  spawn Walker()
  loop {
    declare(k)
    spread(k)
    rows +%= foe_hp(row)
    for x in grid[k] {
      grid[k][(x % 8) as u8] +%= 1
      walked +%= x as u16
    }
    let across = patterns[s].parts[k]
    patterns[s].parts[k].trick +%= 5
    wait 1
    kept +%= across.trick as u16 + across.steps[4].note as u16
    patterns[s].parts[k].trick +%= 2
    k = (k + 1) % 3
    if k == 0 {
      s = 1 - s
      row = foes.B
    }
  }
  on told(p) { told_sum +%= p.trick as u16 + p.steps[2].note as u16 }
}
start S
";

#[test]
fn a_record_copied_from_a_computed_index_into_a_new_place_agrees() {
    must_agree("computed-copies", SHAPES, &ticks(20));
}

/// A statement that can run an effectful default pins its reads, so a
/// declaration in it keeps the staged copy (pinned.rs); both agree.
const PINNED: &str = r"game ComputedPinned { target: dmg, edition: 1 }
var n: u8 = 0
proc bump() -> u8 {
  n +%= 1
  return n % 2
}
record Pick { at: u8 = bump(), other: u8 = 0 }
record Cell { a: u8, b: u8, c: u16 }
var cells: Cell[4]
var got: u16 = 0
proc f() {
  var c = cells[Pick().at + 1]
  got +%= c.a as u16 + c.b as u16 + c.c
}
scene S {
  for i in 0..4 { cells[i] = Cell(a: i * 3, b: i + 1, c: (i as u16) * 100) }
  loop {
    f()
    yield
  }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pinned_statements_computed_declaration_agrees() {
    must_agree("computed-pinned", PINNED, &ticks(6));
}
