//! The seamless tileset stream always makes progress, as the part stream
//! does (04 §7 ▸ Tile data under `seamless`; issue i4LhNK). A tick in which
//! the stream runs and the room under B holds no tile counts one, except
//! while the new scene's map draw is still landing. After
//! `STREAM_STARVE_TICKS` (4) in a row, the next tick starts with a frame of
//! its own, in which the stream's share of an empty tick, 4 tiles on `dmg`,
//! drains alone. When either stream has counted four, one that has counted
//! at all goes in the same frame, the tiles ahead of the part unit. The
//! ROM's twin is ldh-oracle's tile_starve_rom.rs.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

fn run(src: &str, ticks: u32, p: Placement) -> Vec<TraceRecord> {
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

fn tiles(rs: &[TraceRecord]) -> Vec<u32> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().tiles)
        .collect()
}

fn blocked(rs: &[TraceRecord]) -> Vec<u32> {
    rs.iter()
        .map(|r| r.display.as_ref().unwrap().blocked)
        .collect()
}

fn tear(rs: &[TraceRecord]) -> u32 {
    rs.last().unwrap().display.as_ref().unwrap().tear
}

/// The first tick from which `loading` stays false, after it was true.
fn loaded_at(rs: &[TraceRecord]) -> usize {
    let last = rs
        .iter()
        .rposition(|r| r.stream.as_ref().unwrap().loading)
        .expect("it loaded");
    assert!(last + 1 < rs.len(), "still loading: {:?}", tiles(rs));
    last + 1
}

/// A stream set of `n` tiles for A to B and C to B, and B holding `lead`.
fn placement(n: u32) -> Placement {
    let mut p = Placement::default();
    p.stream_sets.insert(("A".into(), "B".into()), n);
    p.stream_sets.insert(("C".into(), "B".into()), n);
    p.part_tiles.insert(("lead".into(), "hat".into()), 8);
    p.holds.insert(("B".into(), "lead".into()));
    p
}

/// `n` one-cell writes: each charges 6, behind the header's 8. 24 leave 18
/// of B, under a tile's 21; 23 leave 24; 15 leave 72, three tiles but no
/// part unit.
fn cells(n: u32) -> String {
    format!(
        "for k in 0..{n} {{\n      \
         if flip {{ settile(m, k % 20, k / 20, ts.wall) }} else {{ settile(m, k % 20, k / 20, ts.empty) }}\n    }}"
    )
}

/// Scene A, a one-cell map, then B by the seamless `goto` at tick 1. B shows
/// a two-row map, so its draw lands in its own tick, tick 2; from tick 3 on,
/// where the stream runs, it runs `each` every tick.
fn change(goto: &str, head: &str, allow: &str, before: &str, each: &str) -> String {
    let rows = vec![".".repeat(20); 2].join("\n");
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n{head}\
         map ma cell 8 legend {{ '.': empty }} \"\"\"\n.\n\"\"\"\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         var flip: bool = false\nvar n: u8 = 0\n\
         scene A {{\n  map ma\n  wait 1\n  {goto}\n}}\n\
         scene B {allow} {{\n  map m\n{before}  wait 1\n  loop {{\n    flip = !flip\n    n +%= 1\n    {each}\n    yield\n  }}\n}}\n\
         start A\n"
    )
}

/// Ticks 3 to 6 queue no tile, so tick 7 starts with a frame of 4; again at
/// 11, 15 and 19.
#[test]
fn a_scene_that_leaves_no_room_still_finishes_loading() {
    let src = change("goto B seamless", "", "", "", &cells(24));
    let rs = run(&src, 24, placement(14));
    let mut want = vec![0];
    want.extend([14; 6]);
    for left in [10, 6, 2] {
        want.extend([left; 4]);
    }
    want.extend([0; 5]);
    assert_eq!(tiles(&rs), want);
    assert_eq!(loaded_at(&rs), 19);
    assert_eq!(tear(&rs), 0);
    // Nothing was left queued, so each frame is one drain.
    assert_eq!(blocked(&rs)[6..8], [0, 1]);
    assert_eq!(blocked(&rs)[23], 4);
}

/// The control: one cell fewer leaves a tile's room every tick.
#[test]
fn a_tick_that_leaves_a_tiles_room_forces_no_frame() {
    let src = change("goto B seamless", "", "", "", &cells(23));
    let rs = run(&src, 20, placement(14));
    let want: Vec<u32> = (0..20u32)
        .map(|t| match t {
            0 => 0,
            1 | 2 => 14,
            t => 14u32.saturating_sub(t - 2),
        })
        .collect();
    assert_eq!(tiles(&rs), want);
    assert_eq!(blocked(&rs)[19], 0);
}

/// The new scene's first tick opens with its map draw and streams no tile,
/// however little the draw is, as the cartridge does.
#[test]
fn the_new_scenes_first_tick_streams_no_tile() {
    for goto in ["goto B seamless", "goto B seamless fade 2"] {
        let rs = run(&change(goto, "", "", "", ""), 12, placement(14));
        let b = rs.iter().position(|r| r.scene == "B").unwrap();
        assert_eq!(tiles(&rs)[b..b + 3], [14, 14, 10], "{goto}");
    }
}

#[test]
fn a_faded_change_that_starves_finishes_and_fades_in() {
    let src = change("goto B seamless fade 2", "", "", "", &cells(24));
    let rs = run(&src, 40, placement(8));
    let done = loaded_at(&rs);
    assert!(
        rs[done].stream.as_ref().unwrap().fade.is_some(),
        "the fade in begins"
    );
    assert!(
        rs[done + 2].stream.as_ref().unwrap().fade.is_none(),
        "and ends"
    );
    assert_eq!(tear(&rs), 0);
}

/// A scene that tears on purpose never empties its backlog by itself: the
/// forced frame drains it first.
#[test]
fn a_lasting_backlog_drains_before_the_forced_tiles() {
    let src = change("goto B seamless", "", "allow tear", "", &cells(40));
    let rs = run(&src, 30, placement(14));
    assert!(rs[5].display.as_ref().unwrap().backlog.visible > 0);
    loaded_at(&rs);
}

/// The map draw still landing is loading's own progress: the ticks it fills
/// are not counted, however many there are, and force no frame.
#[test]
fn ticks_the_map_draw_still_fills_are_not_counted() {
    // 16 rows of 32 and 36 cells behind them: the group of B's first tick,
    // tick 2, drains until tick 7, and leaves no tile's room in ticks 3 to 6.
    let rows = vec![".".repeat(32); 16].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map ma cell 8 legend {{ '.': empty }} \"\"\"\n.\n\"\"\"\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         scene A {{\n  map ma\n  wait 1\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  for k in 0..36 {{ settile(m, k % 20, k / 20, ts.wall) }}\n  wait 40\n}}\n\
         start A\n"
    );
    let rs = run(&src, 20, placement(14));
    assert_eq!(tiles(&rs)[1..8], [14, 14, 14, 14, 14, 14, 10]);
    assert_eq!(blocked(&rs)[19], 0);
}

const SINGER: &str = "sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
     actor Singer 16x16 sprite lead { }\n";

/// B newly holds `lead`, whose 8 tiles wait in the part stream beside the
/// set. Both starve from tick 3, so one frame serves both.
#[test]
fn tiles_and_parts_that_starve_together_share_a_frame() {
    let src = change(
        "goto B seamless",
        SINGER,
        "",
        "  spawn Singer\n",
        &cells(24),
    );
    let rs = run(&src, 40, placement(14));
    // A unit in tick 1 and tick 2: the set's 14 and 4 part tiles wait.
    assert_eq!(tiles(&rs)[1..4], [20, 18, 18]);
    assert_eq!(tiles(&rs)[7], 12, "4 tiles and a unit");
    assert_eq!(tiles(&rs)[11], 6);
    assert_eq!(*tiles(&rs).last().unwrap(), 0);
    loaded_at(&rs);
    assert!(!rs[39].stream.as_ref().unwrap().sprites["lead"].pending);
    // Frames at 7, 11, 15 and 19, one drain each.
    assert_eq!(blocked(&rs)[39], 4);
    assert_eq!(tear(&rs), 0);
}

/// The parts have counted four ticks and the tiles two: the tiles go in the
/// parts' frame rather than take one of their own two ticks later.
#[test]
fn a_stream_that_has_counted_goes_in_the_others_frame() {
    // Two ticks leave three tiles' room and no unit's, then none.
    let each = format!(
        "if n <= 2 {{\n    {}\n    }} else {{\n    {}\n    }}",
        cells(15),
        cells(24)
    );
    let src = change("goto B seamless", SINGER, "", "  spawn Singer\n", &each);
    let rs = run(&src, 40, placement(14));
    assert_eq!(tiles(&rs)[1..12], [20, 18, 15, 12, 12, 12, 6, 6, 6, 6, 0]);
    assert_eq!(blocked(&rs)[39], 2);
    assert_eq!(loaded_at(&rs), 11);
}

/// A second change starts its count from nothing.
#[test]
fn a_second_change_counts_from_nothing() {
    let rows = vec![".".repeat(20); 2].join("\n");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map ma cell 8 legend {{ '.': empty }} \"\"\"\n.\n\"\"\"\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         var flip: bool = false\n\
         scene A {{\n  map ma\n  wait 1\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  wait 1\n  loop {{\n    flip = !flip\n    {}\n    if !loading {{ goto C }}\n    yield\n  }}\n}}\n\
         scene C {{\n  map ma\n  wait 1\n  goto B seamless\n}}\n\
         start A\n",
        cells(24),
    );
    let rs = run(&src, 40, placement(6));
    let starts: Vec<usize> = (1..rs.len())
        .filter(|&t| rs[t].scene == "B" && rs[t - 1].scene != "B")
        .collect();
    assert!(starts.len() >= 2, "{starts:?}");
    for b in &starts[..2] {
        assert_eq!(tiles(&rs)[*b..b + 7], [6, 6, 6, 6, 6, 6, 2], "from {b}");
    }
}
