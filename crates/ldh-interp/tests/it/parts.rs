//! Sprite parts (04 §7 ▸ Sprite parts; leaf 5ZlUlV): a part is a field of
//! the sprite, its look lasting the program's life; in a scene whose tile
//! set holds the sprite an assignment adds the tiles whose version
//! changed to the stream, which takes the room each tick's other writes
//! leave, and the sprite's `pending` is true until they land; a tile
//! already waiting is retargeted, not queued twice; in any other scene
//! the assignment sets the look and queues nothing. Traced as 06 ▸
//! Streaming in the trace says. Which tiles a part draws in, and which
//! scenes hold the sprite, are the placement's (open question 475), so
//! the run is given them. `dmg`: 7 tiles a tick with nothing else written.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1 }\n\
     sprite lead 16x16 (rest) part hat (bare, narrow, wide) part eyes from \"eyes.png\" (plain, shades)\n\
     actor Singer 16x16 sprite lead { }\n\
     var hat_read: u8 = 9\nvar was_pending: bool = false\nvar now_pending: bool = true\n";

/// Scene A holds `lead` (it shows a Singer); scene B does not.
fn program(a_body: &str) -> String {
    format!(
        "{HEAD}scene A {{\n  spawn Singer\n  wait 1\n{a_body}  wait 40\n}}\n\
         scene B {{\n  wait 40\n}}\nstart A\n"
    )
}

fn placement() -> Placement {
    let mut p = Placement::default();
    p.part_tiles.insert(("lead".into(), "hat".into()), 8);
    p.part_tiles.insert(("lead".into(), "eyes".into()), 14);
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

/// `(hat, eyes, pending, tiles)` for `lead` after each tick.
fn lead(rs: &[TraceRecord]) -> Vec<(String, String, bool, u32)> {
    rs.iter()
        .map(|r| {
            let s = r.stream.as_ref().unwrap();
            let l = &s.sprites["lead"];
            (
                l.variants["hat"].clone(),
                l.variants["eyes"].clone(),
                l.pending,
                s.tiles,
            )
        })
        .collect()
}

fn look(hat: &str, eyes: &str, pending: bool, tiles: u32) -> (String, String, bool, u32) {
    (hat.into(), eyes.into(), pending, tiles)
}

/// A hat of 8 tiles lands whole in the tick it is assigned: the room is
/// four units of two tiles, 8 [I: floor((170 - 8) / 37)], and the stream
/// is queued a unit (32 + E = 37) at a time. `pending` reads true in the
/// tick after the assignment and false once they have landed, and the
/// part reads back what was assigned at once.
#[test]
fn a_wear_streams_the_parts_tiles_and_pending_clears_when_they_land() {
    let body = "  lead.hat = .wide\n  lead.eyes = .shades\n  hat_read = lead.hat as u8\n  wait 1\n  was_pending = lead.pending\n  wait 2\n  now_pending = lead.pending\n";
    let rs = run(&program(body), 5);
    assert_eq!(
        lead(&rs),
        [
            look("bare", "plain", false, 0),
            look("wide", "shades", true, 14),
            look("wide", "shades", true, 6),
            look("wide", "shades", false, 0),
            look("wide", "shades", false, 0),
        ]
    );
    let v = &rs[4].vars;
    assert_eq!(v["hat_read"], 2);
    assert_eq!(v["was_pending"], 1);
    assert_eq!(v["now_pending"], 0);
}

/// A second assignment to a part whose tiles still wait retargets them:
/// they are not queued twice. Another part's tiles are added.
#[test]
fn a_waiting_parts_tiles_are_retargeted_not_queued_twice() {
    // Tick 1 lands the hat's 8 whole; tick 2 sets it again, 8 more, and
    // the eyes add 14: 22, of which tick 2's room is 8, and an entry is a
    // unit (two tiles), so the counts stay even: 14 then 6.
    let body = "  lead.hat = .wide\n  wait 1\n  lead.hat = .narrow\n  lead.eyes = .shades\n";
    let rs = run(&program(body), 5);
    let tiles: Vec<u32> = lead(&rs).iter().map(|l| l.3).collect();
    assert_eq!(tiles, [0, 0, 14, 6, 0]);
    assert_eq!(lead(&rs)[2].0, "narrow");
}

/// 04 §7 ▸ Sprite parts: the stream queues a slot's two tiles in one entry,
/// a unit, charged 32 + E = 37, so a tick with nothing else written takes
/// floor((170 - 8) / 37) = 4 units, 8 tiles, where a tile's 21 took 7: a
/// 22-tile stream is 8 then 8 then 6, never an odd count.
#[test]
fn a_part_streams_a_unit_of_two_tiles_at_the_rooms_rate() {
    let body = "  lead.hat = .wide\n  lead.eyes = .shades\n  wait 1\n  wait 1\n";
    let rs = run(&program(body), 4);
    let tiles: Vec<u32> = lead(&rs).iter().map(|l| l.3).collect();
    assert_eq!(tiles, [0, 14, 6, 0]);
    assert!(lead(&rs)[1].2, "pending while the eyes wait");
    assert!(lead(&rs)[2].2, "still pending with 6 to land");
    assert!(!lead(&rs)[3].2, "and false once all have landed");
}

/// In a scene that does not hold the sprite an assignment sets the look
/// and queues nothing; the look outlives the scene change.
#[test]
fn a_scene_without_the_sprite_queues_nothing_and_the_look_lasts() {
    let src = format!(
        "{HEAD}scene A {{\n  wait 1\n  goto B\n}}\n\
         scene B {{\n  lead.eyes = .shades\n  wait 1\n  goto A\n}}\nstart A\n"
    );
    let rs = run(&src, 6);
    let l = lead(&rs);
    assert_eq!(l[2], look("bare", "shades", false, 0));
    assert_eq!(rs[3].scene, "A");
    assert_eq!(
        l[5],
        look("bare", "shades", false, 0),
        "the look is not reset"
    );
}

/// In the first tick behind a scene start's implicit cut, the tiles are
/// written at once and `pending` stays false.
#[test]
fn behind_the_implicit_cut_the_tiles_are_written_at_once() {
    let src =
        format!("{HEAD}scene A {{\n  spawn Singer\n  lead.hat = .wide\n  wait 40\n}}\nstart A\n");
    let rs = run(&src, 2);
    assert_eq!(lead(&rs)[0], look("wide", "plain", false, 0));
}
