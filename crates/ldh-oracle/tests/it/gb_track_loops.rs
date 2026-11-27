//! The register tracker on the forward solver (ldh-gb track/walk.rs; leaf
//! g1BPEM): facts carried round loops and layout-only back edges, equal
//! places kept by relation at joins, `HL` followed through `inc hl`, and
//! liveness from the backward solver. The text-level rules are tested in
//! ldh's tests/it/track_loops.rs; here a program with the loops the
//! lowering emits (for over arrays of records, nested, with branches,
//! calls and a wait inside) is built with every step on and run against
//! the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const PROGRAM: &str = r"game GbTrackLoops { target: dmg, edition: 1 }
record Cell { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4 }
var cells: Cell[6]
var other: Cell[3]
var t: u8 = 0
var sum: u8 = 0
var turns: u8 = 0
proc nudge(inout c: Cell, k: u8) {
  c.a = c.a +% k
  c.d = c.d +% c.a
}
proc sweep(inout c: Cell, k: u8) {
  for i in 0..3 {
    if c.a > i {
      c.b = c.b +% 1
    } else {
      c.c = c.c +% c.b
    }
    c.d = c.d +% c.c
  }
  for j in 0..2 {
    for i in 0..2 {
      c.a = c.a +% i +% j
      if k & 1 == 0 {
        nudge(&other[(k + i) & 1], k)
      }
    }
    c.b = c.b +% c.a
  }
}
scene S {
  every frame {
    for i in 0..6 {
      sweep(&cells[i], t +% i)
      sum = sum +% cells[i].d +% cells[i].b
    }
    t += 1
  }
  loop {
    for i in 0..3 {
      turns = turns +% other[i].a
      yield
    }
  }
}
start S
";

/// The module's smoke: every step on, the ROM agrees with the interpreter.
#[test]
fn loops_over_records_with_every_step_on_agree_with_the_interpreter() {
    let all = ldh_gb::TrackSwitches {
        meet: true,
        loops: true,
        relations: true,
        hl_steps: true,
        reoffset: true,
        live_flow: true,
        dead_temps: true,
        ..ldh_gb::TrackSwitches::OFF
    };
    ldh_gb::track_with(all, || must_agree("gbtrack-loops", PROGRAM, &ticks(60)));
}
