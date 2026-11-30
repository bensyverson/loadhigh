//! Review rv-stream's probes of the paced part stream (04 §7 ▸ Sprite
//! parts, Revisions 1946 and 1966): a unit charged `part_charge` (78), at
//! most `parts_limit` (1) a tick, none in a tick that writes std.sound's
//! image. Both executors agree on each probe (`ldh test --on both` on the
//! same programs with the music app's pulse art), so no comparison sees
//! them: the stream simply never drains and `pending` never clears.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

fn placement() -> Placement {
    let mut p = Placement::default();
    p.part_tiles.insert(("lead".into(), "hat".into()), 8);
    p.holds.insert(("A".into(), "lead".into()));
    p
}

fn run(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap();
    i.set_shape(TraceShape {
        stream: true,
        ..TraceShape::default()
    });
    i.set_placement(placement());
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap();
            i.record()
        })
        .collect()
}

fn pending(rs: &[TraceRecord]) -> Vec<bool> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().sprites["lead"].pending)
        .collect()
}

/// A vibrato, `sound.tune` every tick, writes the image's `pending` mark
/// every tick, so the gate queues no unit ever: the hat's 8 tiles never
/// land and `wait until !lead.pending` hangs.
#[test]
#[ignore = "red probe (issue Sioh0s): the sound gate starves the part stream"]
fn rv_stream_f1_a_tune_every_tick_never_lets_the_hat_land() {
    let src = "game G { target: dmg, edition: 1 }\n\
               use std.sound\n\
               sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
               actor Singer 16x16 sprite lead { }\n\
               scene A {\n  voices all\n  spawn Singer\n  wait 1\n\
                 lead.hat = .wide\n\
                 loop {\n    sound.tune(.pulse1, sound.pitch(24))\n    yield\n  }\n}\n\
               start A\n";
    let p = pending(&run(src, 120));
    assert!(p[2], "the hat waits");
    assert!(!p[119], "and lands within 120 ticks: {p:?}");
}

/// The control: the same program without the tune lands the hat in four
/// ticks, a unit a tick.
#[test]
fn rv_stream_f1_control_without_the_tune_the_hat_lands() {
    let src = "game G { target: dmg, edition: 1 }\n\
               use std.sound\n\
               sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
               actor Singer 16x16 sprite lead { }\n\
               scene A {\n  voices all\n  spawn Singer\n  wait 1\n\
                 lead.hat = .wide\n\
                 loop {\n    yield\n  }\n}\n\
               start A\n";
    let p = pending(&run(src, 20));
    assert!(p[2], "the hat waits");
    assert!(!p[19], "{p:?}");
}

/// A tick whose other writes charge 98 against B (its header and 15
/// one-cell `settile`s at 6 each) leaves ⌊72 ÷ 78⌋ = 0 units, every tick,
/// so the hat never lands; the per-tile rule before `part_charge` left
/// ⌊72 ÷ 21⌋ = 3 tiles. `rows` 14 (charge 92) leaves one unit, the control.
fn hud(rows: u8) -> String {
    let row = ".".repeat(20);
    let map = vec![row; 18].join("\n");
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{map}\n\"\"\"\n\
         var flip: bool = false\n\
         scene A {{\n  map m\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n\
           loop {{\n    flip = !flip\n    for r in 0..{rows} {{\n      \
             if flip {{ settile(m, 19, r, ts.wall) }} else {{ settile(m, 19, r, ts.empty) }}\n    }}\n    yield\n  }}\n}}\n\
         start A\n"
    )
}

#[test]
#[ignore = "red probe (issue Sioh0s): 90 of other writes a tick starve the part stream"]
fn rv_stream_f2_fifteen_cell_writes_a_tick_never_let_the_hat_land() {
    let p = pending(&run(&hud(15), 120));
    assert!(p[2], "the hat waits");
    assert!(!p[119], "and lands within 120 ticks: {p:?}");
}

#[test]
fn rv_stream_f2_control_fourteen_cell_writes_let_it_land() {
    let p = pending(&run(&hud(14), 40));
    assert!(p[2], "the hat waits");
    assert!(!p[39], "{p:?}");
}
