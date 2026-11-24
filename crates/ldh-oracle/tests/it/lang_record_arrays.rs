//! Leaf nyj38v: arrays whose elements are records, unions or arrays on
//! the ROM (patterns.md Errata 171): laid out element after element, an
//! element reached at a constant index as its leaves there and at a
//! computed one through a cursor set to the array's address plus the
//! index times the element's size, nested as the music app's Song nests
//! (`song.patterns[p].parts[v].steps[s].note`). Each program copies what
//! it reads into traced `var`s, written when arrays were not traced;
//! since question 925 (a) every element is compared too (06 ▸ Trace
//! format ▸ Arrays in the trace). Built through gbcli and compared with
//! the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A scaled-down Song (313 bytes, so it crosses a 256-byte page: pattern
/// 3's part 0 has its `gain` on both sides of the line, and its steps and
/// part 1 past it), read and written at computed and constant indexes:
/// scalar fields, compound assignment, a whole element copied between
/// computed indexes, an array of scalars inside the record, and a part
/// passed `inout` to a `proc` that reads and writes it through its
/// pointer at constant and computed indexes.
const SONG: &str = r#"game RecordArrays { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 0 }
record Part { steps: Step[8], gain: u16 = 300, timbre: u8 = 0 }
record Pattern { parts: Part[4], own: bool = false }
record Song { tempo: u8 = 6, lineup: u8[7], patterns: Pattern[4] }
var tune: Song
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: bool = false
var e: u8 = 0
var g: u16 = 0
var h: u16 = 0
var k: u8 = 0
var m: u8 = 0
proc touch(inout pt: Part, i: u8) {
  pt.gain += 257
  pt.steps[i].note = pt.steps[7].len +% i
  pt.steps[7].len += 3
}
scene S {
  every frame {
    let p = t % 4
    let v = (t / 4) % 4
    let s = t % 8
    tune.patterns[p].parts[v].steps[s].note = t
    tune.patterns[p].parts[v].steps[s].len += 1
    a = tune.patterns[3 - p].parts[v].steps[s].note
    b = tune.patterns[p].parts[v].steps[(s + 1) % 8].len
    tune.patterns[p].parts[v].timbre = t +% 7
    c = tune.patterns[3].parts[0].timbre
    tune.patterns[3].parts[v].gain += 1000
    g = tune.patterns[3].parts[0].gain
    h = tune.patterns[p].parts[v].gain
    tune.patterns[3 - p].parts[(v + 1) % 4] = tune.patterns[p].parts[v]
    e = tune.patterns[3].parts[1].steps[s].note +% tune.lineup[s % 7]
    tune.lineup[s % 7] = t
    d = tune.patterns[p].own
    tune.patterns[p].own = !d
    touch(&tune.patterns[3].parts[t % 2], s)
    k = tune.patterns[3].parts[0].steps[s].note
    m = tune.patterns[3].parts[1].steps[7].len
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_nested_array_of_records_agrees_with_the_interpreter_across_a_page() {
    must_agree("record-arrays", SONG, &ticks(40));
}

/// Arrays of unions and of arrays: a `match` on an element at a computed
/// index, a variant stored at one, rows of a two-dimensional array, and
/// an array of records with defaults that start each element (a `var`
/// with no start value, as 04 ▸ Power-on starts it), copied whole, and an
/// array of scalars copied whole into a `let`.
const SHAPES: &str = r#"game ShapeArrays { target: dmg, edition: 1 }
union Shape { Dot, Box(w: u8, h: u8), Tone(f: u16) }
record Cell { hp: u8 = 9, shape: Shape = .Box(w: 2, h: 3) }
var shapes: Shape[3]
var grid: u8[4][3]
var cells: Cell[5]
var keep: Cell[5]
var nums: u8[4]
var kept: u8 = 0
var t: u8 = 0
var area: u16 = 0
var row: u8 = 0
var hp: u8 = 0
var wide: u8 = 0
scene S {
  every frame {
    let i = t % 3
    if t % 4 == 0 { shapes[i] = .Box(w: t, h: 2) } else if t % 4 == 1 { shapes[i] = .Tone(f: 1000 + t as u16) } else if t % 4 == 2 { shapes[i] = .Dot }
    match shapes[(t + 1) % 3] {
      .Dot => { area = 1 }
      .Box(w, h) => { area = w as u16 * h as u16 }
      .Tone(f) => { area = f }
    }
    grid[t % 4][i] = t
    row = grid[(t + 1) % 4][(t + 2) % 3] +% grid[0][i]
    let j = t % 5
    cells[j].hp -= 1
    hp = cells[(j + 3) % 5].hp
    match cells[j].shape {
      .Box(w, h) => { wide = w +% h }
      _ => { wide = 0 }
    }
    cells[(j + 1) % 5].shape = shapes[i]
    keep = cells
    nums[t % 4] = t
    let copy = nums
    kept = keep[(j + 2) % 5].hp +% copy[3]
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn arrays_of_unions_and_of_arrays_agree_with_the_interpreter() {
    must_agree("shape-arrays", SHAPES, &ticks(30));
}
