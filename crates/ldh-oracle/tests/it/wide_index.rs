//! Leaf 16wyem: a `u16` index into a top-level array, read by `LoadAt` (a
//! `let` table or a `var` array past 256 rows, and a raster band's table
//! read), each built through gbcli and compared with the interpreter tick
//! by tick (06 Revision 1850). std.racer's SWAY, ROLL and LINE tables are
//! read this way.

use crate::rv114_probes::{must_agree, ticks};

/// A `u8`, an `i8` and a `u16` table past 256 rows, a `var` array past 256
/// rows read and written at a `u16` index, and an index sum of two widths.
const TABLES: &str = r#"game WideIndex { target: dmg, edition: 1 }
let BYTES: u8[600] = [for i in 0..600: ((i * 7) % 251) as u8]
let SIGNED: i8[600] = [for i in 0..600: ((i % 100) as i8) - 50]
let WORDS: u16[300] = [for i in 0..300: (i as u16) * 211]
var cells: u8[300] = [for i in 0..300: 0]
var t: u16 = 0
var a: u8 = 0
var b: i8 = 0
var c: u16 = 0
var d: u8 = 0
var e: u8 = 0
fn row(r: u8, base: u16) -> u8 { return BYTES[base + (r as u16)] }
scene S {
  every frame {
    let i = (t * 5) % 600
    a = BYTES[i]
    b = SIGNED[(i + 3) % 600]
    c = WORDS[i % 300]
    cells[(t % 300)] = (t as u8) +% 1
    d = cells[((t + 299) % 300)]
    e = row((t as u8) & 15, 256 + t % 300)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_u16_index_into_let_and_var_arrays_agrees_with_the_interpreter() {
    must_agree("wide-index", TABLES, &ticks(40));
}

/// A raster band whose value is a table read at a `u16` index, as
/// std.racer's `SWAY[view.x_row + (line as u16)]`.
const BAND: &str = r#"game WideBand { target: dmg, edition: 1 }
let SWAY: u8[1296] = [for i in 0..1296: ((i * 3) % 200) as u8]
var row: u16 = 0
var n: u8 = 0
raster curve scroll.x {
  lines 72..144: SWAY[row + (line as u16)]
}
scene S {
  raster curve
  every frame {
    n +%= 1
    row = (n as u16 % 17) * 72
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_band_reading_a_table_at_a_u16_index_agrees() {
    must_agree("wide-band", BAND, &ticks(20));
}

/// std.racer's road as its game uses it (06 Revision 1850): the SWAY and
/// ROLL bands read at a `u16` row plus the line, `look` moving the rows
/// with the track's curve and hill, and `show` placing rivals through
/// ROW_OF and LINE. The tables fold into ROM data (a `fn` called in a table
/// rule folds), so a program holding all four fits in WRAM. The trace and
/// every line agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_std_racers_road_bands_and_rivals_agree() {
    let src = r#"game Road { target: dmg, edition: 1 }
use std.racer
use std.racer { Rival }
let TRACK: racer.Segment[4] = [
  racer.Segment(length: 20),
  racer.Segment(length: 20, curve: 5, hill: 2),
  racer.Segment(length: 20, curve: -8, hill: -3),
  racer.Segment(length: 20, curve: 2, hill: 4),
]
var view: racer.View = racer.View()
var run: racer.Run = racer.Run()
var car: racer.Car = racer.Car(speed: 2)
raster curve scroll.x {
  lines 16..72: view.sky_x
  lines 72..144: racer.SWAY[view.x_row + (line as u16)] as! u8
}
raster hills scroll.y {
  lines 16..72: view.sky_y
  lines 72..144: racer.ROLL[view.y_row + (line as u16)]
}
actor Other: Rival 32x16 {
  gap: px = 0
  lane: i8 = 0
  pace: fx = 2.5
}
pool others: Other[3]
scene Race {
  raster curve
  raster hills
  spawn Other(gap: 30, lane: -32, pace: 3) in others
  spawn Other(gap: 120, lane: 16, pace: 2.5) in others
  loop {
    let passed = racer.travel(&run, TRACK[run.seg], 4, car.speed)
    racer.cruise(others, car.speed)
    racer.look(&view, TRACK[run.seg], run.odo, car.speed)
    racer.show(others, view)
    yield
  }
}
start Race
"#;
    crate::raster_rom::agrees_at("racerroad", src, &[3, 25, 44]);
}
