//! The paced part stream always makes progress (04 §7 ▸ Sprite parts,
//! Revision 2000; review rv-stream, issue Sioh0s). A tick queues no unit
//! when it strikes or stops a note, or when its other writes leave no room
//! under B for one. After `STREAM_STARVE_TICKS` (4) such ticks in a row with
//! a part waiting, the next tick starts with a frame of its own: what
//! earlier ticks left queued drains, then one unit drains alone. Each such
//! drain counts in `display.blocked`. The ROM's twin of these shapes is
//! ldh-oracle's parts_starve_rom.rs.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

fn placement() -> Placement {
    let mut p = Placement::default();
    p.part_tiles.insert(("lead".into(), "hat".into()), 8);
    p.holds.insert(("A".into(), "lead".into()));
    p
}

fn run_with(src: &str, ticks: u32, p: Placement) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap();
    i.set_shape(TraceShape {
        stream: true,
        display: true,
        ..TraceShape::default()
    });
    i.set_placement(p);
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap();
            i.record()
        })
        .collect()
}

fn run(src: &str, ticks: u32) -> Vec<TraceRecord> {
    run_with(src, ticks, placement())
}

fn tiles(rs: &[TraceRecord]) -> Vec<u32> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().tiles)
        .collect()
}

fn pending(rs: &[TraceRecord]) -> Vec<bool> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().sprites["lead"].pending)
        .collect()
}

fn blocked(rs: &[TraceRecord]) -> Vec<u32> {
    rs.iter()
        .map(|r| r.display.as_ref().unwrap().blocked)
        .collect()
}

/// A scene that dresses the lead in tick 1 and then runs `each` every tick
/// from that one on.
fn sounding(each: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         use std.sound\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         var n: u8 = 0\n\
         scene A {{\n  voices all\n  spawn Singer\n  wait 1\n\
           lead.hat = .wide\n\
           loop {{\n    {each}\n    yield\n  }}\n}}\n\
         start A\n"
    )
}

/// The hat's 8 tiles a unit a tick from tick 1, as a quiet scene streams
/// them.
const FREE: [u32; 6] = [0, 6, 4, 2, 0, 0];

/// A unit in each fifth tick: tick 1 queues the hat and ticks 1 to 4 queue
/// no unit, so tick 5 starts with one alone; again at ticks 9, 13 and 17.
fn every_fourth() -> Vec<u32> {
    let mut want = vec![0];
    for left in [8, 6, 4, 2] {
        want.extend([left; 4]);
    }
    want.extend([0; 3]);
    want
}

/// A vibrato, `sound.tune` every tick, moves a sounding note's pitch: it is
/// not a note start, so the stream does not yield to it.
#[test]
fn rv_stream_f1_a_tune_every_tick_does_not_hold_the_stream() {
    let rs = run(&sounding("sound.tune(.pulse1, sound.pitch(24))"), 6);
    assert_eq!(tiles(&rs), FREE);
    assert!(rs[2].sound.is_some(), "the tune is the tick's sound work");
}

/// The wave voice's volume and a voice's pan are single register writes: the
/// stream does not yield to them either.
#[test]
fn rv_stream_f1_a_volume_or_a_pan_every_tick_does_not_hold_the_stream() {
    for each in [
        "sound.volume(.half)",
        "sound.pan(.pulse1, .left)",
        "sound.master(5, 5)",
    ] {
        assert_eq!(tiles(&run(&sounding(each), 6)), FREE, "{each}");
    }
}

/// A strike, a stop or a new wave shape (which stops the voice) every tick
/// holds the stream four ticks, then a unit goes in a frame of its own.
#[test]
fn rv_stream_f1_a_note_every_tick_still_lets_the_hat_land() {
    for each in [
        "sound.pulse(.one, sound.Tone(), sound.pitch(24))",
        "sound.stop(.pulse1)",
        "sound.shape([8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8])",
    ] {
        let rs = run(&sounding(each), 20);
        assert_eq!(tiles(&rs), every_fourth(), "{each}");
        assert!(!pending(&rs)[19], "{each}");
        assert_eq!(
            blocked(&rs)[..6],
            [0, 0, 0, 0, 0, 1],
            "{each}: the unit's own frame is a drain outside a tick"
        );
        assert_eq!(blocked(&rs)[19], 4, "{each}: one a unit");
    }
}

/// The control: a quiet scene lands the hat in four ticks, a unit a tick,
/// with no frame of its own.
#[test]
fn rv_stream_f1_control_without_the_tune_the_hat_lands() {
    let rs = run(&sounding("n += 1"), 6);
    assert_eq!(tiles(&rs), FREE);
    assert_eq!(blocked(&rs)[5], 0);
}

/// A tick whose other writes charge 98 against B (its header and 15
/// one-cell `settile`s at 6 each) leaves ⌊72 ÷ 78⌋ = 0 units; `rows` 14
/// (charge 92) leaves one, the control.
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

/// The forced unit drains alone, so the tick's 98 still drains whole in its
/// own frame: no tear, and nothing left over.
#[test]
fn rv_stream_f2_fifteen_cell_writes_a_tick_still_let_the_hat_land() {
    let rs = run(&hud(15), 20);
    assert_eq!(tiles(&rs), every_fourth());
    for (tick, r) in rs.iter().enumerate() {
        let d = r.display.as_ref().unwrap();
        assert_eq!((d.tear, d.backlog.visible), (0, 0), "tick {tick}");
    }
    assert_eq!(blocked(&rs)[19], 4);
}

#[test]
fn rv_stream_f2_control_fourteen_cell_writes_let_it_land() {
    let rs = run(&hud(14), 6);
    assert_eq!(tiles(&rs), FREE);
    assert_eq!(blocked(&rs)[5], 0);
}

/// Ticks that start notes and ticks that leave no room, turn about, starve
/// the stream as either alone does.
#[test]
fn rv_stream_notes_and_writes_turn_about_still_let_the_hat_land() {
    let src = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n\
         use std.sound\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead { }\n\
         map m cell 8 ram legend { '.': empty } \"\"\"\n....................\n\"\"\"\n\
         var flip: bool = false\n\
         scene A {\n  voices all\n  map m\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n\
           loop {\n    flip = !flip\n    if flip {\n      sound.stop(.pulse1)\n    } else {\n      \
             for c in 0..15 { settile(m, c, 0, ts.wall) }\n    }\n    yield\n  }\n}\n\
         start A\n";
    assert_eq!(tiles(&run(src, 20)), every_fourth());
}

/// In a scene that tears on purpose, a backlog never empties by itself. The
/// stream's frame first drains what earlier ticks left, so the unit still
/// lands, and no drain applies what a tick's own drain would not have.
#[test]
fn rv_stream_a_lasting_backlog_drains_before_the_forced_unit() {
    let row = ".".repeat(20);
    let map = vec![row; 18].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{map}\n\"\"\"\n\
         scene A allow tear {{\n  map m\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n\
           loop {{\n    for r in 0..15 {{\n      settile(m, 0, r, ts.wall)\n      settile(m, 19, r, ts.wall)\n    }}\n    yield\n  }}\n}}\n\
         start A\n"
    );
    let rs = run(&src, 20);
    assert!(
        rs[4].display.as_ref().unwrap().backlog.visible > 0,
        "the writes pass B, so a backlog stands"
    );
    assert!(!pending(&rs)[19], "{:?}", tiles(&rs));
}

/// A cut's scene start drops what waits and the count with it: three held
/// ticks in A count nothing in B, whose own hat then waits four held ticks.
#[test]
fn rv_stream_a_cut_drops_the_wait_and_its_count() {
    let src = "game G { target: dmg, edition: 1 }\n\
         use std.sound\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead { }\n\
         scene A {\n  voices all\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n\
           for i in 0..3 {\n    sound.stop(.pulse1)\n    yield\n  }\n  goto B\n}\n\
         scene B {\n  voices all\n  spawn Singer\n  wait 1\n  lead.hat = .narrow\n\
           loop {\n    sound.stop(.pulse1)\n    yield\n  }\n}\n\
         start A\n";
    let mut p = placement();
    p.holds.insert(("B".into(), "lead".into()));
    let rs = run_with(src, 16, p);
    let b = rs
        .iter()
        .position(|r| r.stream.as_ref().unwrap().tiles == 8 && r.scene == "B")
        .expect("B dresses the hat");
    assert_eq!(tiles(&rs)[b..b + 5], [8, 8, 8, 8, 6]);
}

/// A program with two parts: A holds no `lead`, B does, and B's change has
/// a stream set; B's first tick assigns the second part while the entry's
/// first part still waits.
fn into_holder() -> Vec<TraceRecord> {
    let row = ".".repeat(20);
    let rows = vec![row; 18].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide) part eyes from \"eyes.png\" (plain, shades)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         scene A {{\n  wait 1\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  spawn Singer\n  lead.eyes = .shades\n  wait 40\n}}\nstart A\n"
    );
    let mut p = placement();
    p.holds.clear();
    p.holds.insert(("B".into(), "lead".into()));
    p.part_tiles.insert(("lead".into(), "eyes".into()), 14);
    p.stream_sets.insert(("A".into(), "B".into()), 20);
    run_with(&src, 4, p)
}

/// Suspected F4 (leaf Sioh0s): the cartridge's `PartsSet` queues the part's
/// tiles on top of the entry's first part, whether or not any of the stream
/// set has gone, and its `pending` reads the parts' counts alone.
#[test]
fn rv_stream_f4_a_second_part_assigned_while_the_set_waits_queues_it() {
    let rs = into_holder();
    assert_eq!(rs[1].scene, "B");
    assert!(rs[1].stream.as_ref().unwrap().loading);
    // The `goto`'s tick: the set's 20 and the entry's 8 of the first part,
    // 2 landed. B's first tick: the eyes' 14 on top.
    assert_eq!(tiles(&rs)[1..3], [26, 40]);
}

/// 04 §7 ▸ Sprite parts: in a cut's body the tiles are written at once and
/// `pending` stays false, as the cartridge does (issue cUh6sA).
#[test]
fn rv_stream_a_part_assigned_in_a_cut_body_is_written_at_once() {
    for cut in ["cut", "cut fade 1"] {
        for body in ["lead.hat = .wide", "dress()"] {
            let src = format!(
                "game G {{ target: dmg, edition: 1 }}\n\
                 sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
                 actor Singer 16x16 sprite lead {{ }}\n\
                 proc dress() {{ lead.hat = .wide }}\n\
                 scene A {{\n  spawn Singer\n  wait 1\n  {cut} {{ {body} }}\n  wait 9\n}}\n\
                 start A\n"
            );
            let rs = run(&src, 6);
            assert_eq!(tiles(&rs), [0; 6], "{cut} {body}");
            assert!(!pending(&rs).contains(&true), "{cut} {body}");
        }
    }
}

/// What an earlier tick left waiting goes on waiting through a body that
/// assigns another part: the cartridge keeps the count.
#[test]
fn rv_stream_a_cut_bodys_assignment_keeps_what_already_waited() {
    let src = "game G { target: dmg, edition: 1 }\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide) part eyes from \"eyes.png\" (plain, shades)\n\
         actor Singer 16x16 sprite lead { }\n\
         scene A {\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n  \
         cut { lead.eyes = .shades }\n  wait 9\n}\n\
         start A\n";
    let mut p = placement();
    p.part_tiles.insert(("lead".into(), "eyes".into()), 14);
    let rs = run_with(src, 8, p);
    // Tick 1 assigns the hat and arms the cut: its 8 tiles wait, 2 land in
    // the armed tick's flush; the body's eyes queue nothing.
    assert_eq!(tiles(&rs), [0, 6, 4, 2, 0, 0, 0, 0]);
    assert!(pending(&rs)[2]);
}

/// The body runs with the display off, where a full queue lands everything
/// queued, as the cartridge's does: it neither faults nor counts a drain.
#[test]
fn rv_stream_a_cut_body_may_write_more_than_the_queue_holds() {
    let row = ".".repeat(20);
    let map = vec![row; 18].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{map}\n\"\"\"\n\
         var n: u8 = 0\n\
         scene A {{\n  map m\n  wait 1\n  \
         cut {{\n    for r in 0..18 {{\n      for c in 0..20 {{ settile(m, c, r, ts.wall) }}\n    }}\n  }}\n  \
         n = 1\n  wait 9\n}}\nstart A\n"
    );
    let rs = run_with(&src, 5, Placement::default());
    assert_eq!(blocked(&rs), [0; 5]);
    assert_eq!(rs[4].vars["n"], 1);
}

/// A faded cut's armed tick lands with the display off but starts with it
/// on, which is all the cartridge knows then: a due stream takes its frame.
/// Four stops count to the limit, and tick 5 is the cut's armed tick.
#[test]
fn rv_stream_a_faded_cuts_armed_tick_still_takes_a_due_frame() {
    let src = "game G { target: dmg, edition: 1 }\n\
         use std.sound\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead { }\n\
         var n: u8 = 0\n\
         scene A {\n  voices all\n  spawn Singer\n  wait 1\n  lead.hat = .wide\n\
           for i in 0..3 {\n    sound.stop(.pulse1)\n    yield\n  }\n\
           sound.stop(.pulse1)\n  cut fade 1 { n = 1 }\n  wait 9\n}\n\
         start A\n";
    let rs = run(src, 8);
    // Tick 5: the forced unit, then the tick's own, since nothing holds it.
    assert_eq!(tiles(&rs)[..6], [0, 8, 8, 8, 8, 4]);
    assert_eq!(blocked(&rs)[4..6], [0, 1]);
}
