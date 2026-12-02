//! A later part's `shift` composed at build time (04 §7 ▸ Sprite parts,
//! shifts; rulings ▸ Ninetieth round 1; leaf oKMkVI): the part's picture is
//! moved by whole pixels before a frame's units are composed, under the
//! first part's variant the rule names, a pixel moved past the frame's edge
//! is dropped, and the slots frames share are the ones whose later parts
//! are drawn alike there. Tested on small cells without gbcli, as
//! assets_parts.rs does.

use ldh_assets::parts::{Sheets, Unit, clips, compose};
use ldh_ir::ast::{FrameShift, ShiftDecl};
use ldh_ir::lir::PartsArt;

fn solid(c: u8) -> Option<Unit> {
    Some([c; 128])
}

/// A unit with pixel (`x`, `y`) of colour `c`.
fn dot(x: usize, y: usize, c: u8) -> Option<Unit> {
    let mut u = [0; 128];
    u[y * 8 + x] = c;
    Some(u)
}

/// The rule keyed by first-part variant `when` moving `frames`
/// (frame, dx, dy), leaving the part's variants `except` alone.
fn rule(when: u16, frames: &[(u16, i16, i16)], except: &[u16]) -> ShiftDecl {
    ShiftDecl {
        when,
        frames: frames
            .iter()
            .map(|&(frame, dx, dy)| FrameShift { frame, dx, dy })
            .collect(),
        except: except.to_vec(),
    }
}

/// Which pixels unit number `n` of `a` paints, as (x, y, colour).
fn pixels(a: &PartsArt, n: u16) -> Vec<(usize, usize, u8)> {
    let bytes = a.unit(n);
    let mut out = Vec::new();
    for y in 0..16 {
        for x in 0..8 {
            let (lo, hi) = (bytes[2 * y] >> (7 - x) & 1, bytes[2 * y + 1] >> (7 - x) & 1);
            let c = lo | hi << 1;
            if c != 0 {
                out.push((x, y, c));
            }
        }
    }
    out
}

/// What frame `f` shows at its first object under `look`.
fn shown(a: &PartsArt, f: usize, look: &[u16]) -> Vec<(usize, usize, u8)> {
    let slot = a.frames[f][0].slot;
    a.entry(usize::from(slot), look)
        .map_or(Vec::new(), |u| pixels(a, u))
}

/// An 8x16 sprite of `frames` frames, a clear base, parts `who` (`first`
/// variants) and `hat` (`hat`, each a drawing of the hat's, the same under
/// every `who`), with `rules` on the hat.
fn lead(frames: usize, first: usize, hat: &[Option<Unit>], rules: Vec<ShiftDecl>) -> Sheets {
    Sheets {
        name: "lead".into(),
        width: 8,
        height: 16,
        variants: vec![first as u16, hat.len() as u16],
        base: (0..first).map(|_| vec![vec![None]; frames]).collect(),
        later: vec![
            (0..first)
                .map(|_| hat.iter().map(|u| vec![*u]).collect())
                .collect(),
        ],
        shifts: vec![rules],
    }
}

#[test]
fn a_shift_moves_the_part_in_its_frame_alone() {
    let s = lead(2, 1, &[dot(0, 0, 3)], vec![rule(0, &[(1, 2, 3)], &[])]);
    let a = compose(&s).unwrap();
    assert_eq!(shown(&a, 0, &[0, 0]), [(0, 0, 3)]);
    assert_eq!(shown(&a, 1, &[0, 0]), [(2, 3, 3)]);
    assert_eq!(a.slots.len(), 2, "two drawings, two slots");
}

#[test]
fn a_negative_shift_moves_left_and_up() {
    let s = lead(1, 1, &[dot(5, 6, 2)], vec![rule(0, &[(0, -2, -3)], &[])]);
    let a = compose(&s).unwrap();
    assert_eq!(shown(&a, 0, &[0, 0]), [(3, 3, 2)]);
}

#[test]
fn frames_drawn_alike_still_share_a_slot() {
    // rest and change are not moved; sing is: two slots, not three.
    let s = lead(3, 1, &[dot(0, 4, 3)], vec![rule(0, &[(1, 0, -4)], &[])]);
    let a = compose(&s).unwrap();
    assert_eq!(a.slots.len(), 2);
    assert_eq!(a.frames[0][0].slot, a.frames[2][0].slot);
    assert_ne!(a.frames[0][0].slot, a.frames[1][0].slot);
}

#[test]
fn a_zero_offset_costs_nothing() {
    let moved = lead(
        2,
        1,
        &[dot(1, 1, 3)],
        vec![rule(0, &[(0, 0, 0), (1, 0, 0)], &[])],
    );
    let plain = lead(2, 1, &[dot(1, 1, 3)], vec![]);
    let (m, p) = (compose(&moved).unwrap(), compose(&plain).unwrap());
    assert_eq!(m, p);
}

#[test]
fn a_rule_applies_under_its_first_part_variant_alone() {
    // who 0 does not move the hat; who 1 does, in frame 1.
    let s = lead(2, 2, &[dot(0, 0, 3)], vec![rule(1, &[(1, 0, 5)], &[])]);
    let a = compose(&s).unwrap();
    assert_eq!(shown(&a, 1, &[0, 0]), [(0, 0, 3)]);
    assert_eq!(shown(&a, 1, &[1, 0]), [(0, 5, 3)]);
    assert_eq!(shown(&a, 0, &[1, 0]), [(0, 0, 3)]);
    // One slot for frame 0 and one for frame 1: the entries tell who apart.
    assert_eq!(a.slots.len(), 2);
}

#[test]
fn an_excepted_variant_is_not_moved() {
    // Hat 0 moves, hat 1 is fixed.
    let s = lead(
        2,
        1,
        &[dot(0, 0, 3), dot(1, 0, 2)],
        vec![rule(0, &[(1, 0, 4)], &[1])],
    );
    let a = compose(&s).unwrap();
    assert_eq!(shown(&a, 1, &[0, 0]), [(0, 4, 3)]);
    assert_eq!(shown(&a, 1, &[0, 1]), [(1, 0, 2)]);
    assert_eq!(shown(&a, 0, &[0, 0]), [(0, 0, 3)]);
}

#[test]
fn a_pixel_moved_past_the_edge_is_dropped_and_counted() {
    // Two pixels at the top row; shifted up by one, both leave the frame.
    let mut u = [0; 128];
    u[0] = 3;
    u[1] = 2;
    u[8] = 1;
    let s = lead(2, 1, &[Some(u)], vec![rule(0, &[(1, 0, -1)], &[])]);
    let a = compose(&s).unwrap();
    assert_eq!(shown(&a, 1, &[0, 0]), [(0, 0, 1)]);
    assert_eq!(
        clips(&s),
        [ldh_assets::parts::Clip {
            part: 1,
            variant: 0,
            first: 0,
            frame: 1,
            pixels: 2
        }]
    );
    // A shift that keeps everything inside clips nothing.
    let s = lead(2, 1, &[Some(u)], vec![rule(0, &[(1, 0, 1)], &[])]);
    assert!(clips(&s).is_empty());
}

#[test]
fn a_part_moved_wholly_out_of_a_frame_leaves_it_blank_there() {
    let s = lead(2, 1, &[dot(0, 0, 3)], vec![rule(0, &[(1, 0, -1)], &[])]);
    let a = compose(&s).unwrap();
    // The frame draws nothing at its only position: no object, no slot.
    assert!(a.frames[1].is_empty());
    assert_eq!(a.frames[0].len(), 1);
}

#[test]
fn a_shift_into_a_neighbouring_unit_reaches_it_in_that_frame_alone() {
    // 16x16 frames: positions 0 and 1 across. A pixel at the right edge of
    // position 0 moved right one lands in position 1, in frame 1 only.
    let s = Sheets {
        name: "lead".into(),
        width: 16,
        height: 16,
        variants: vec![1, 1],
        base: vec![vec![vec![None, None]; 2]],
        later: vec![vec![vec![vec![dot(7, 2, 3), None]]]],
        shifts: vec![vec![rule(0, &[(1, 1, 0)], &[])]],
    };
    let a = compose(&s).unwrap();
    assert_eq!(a.frames[0].len(), 1, "frame 0 paints at position 0 alone");
    assert_eq!(a.frames[1].len(), 1, "frame 1 paints at position 1 alone");
    assert_eq!(a.frames[0][0].dx, 0);
    assert_eq!(a.frames[1][0].dx, 8);
    assert_eq!(shown(&a, 1, &[0, 0]), [(0, 2, 3)]);
}

#[test]
fn a_base_that_differs_still_splits_slots_as_before() {
    // Two base drawings at one position; the hat is moved in frame 1.
    let s = Sheets {
        name: "lead".into(),
        width: 8,
        height: 16,
        variants: vec![1, 1],
        base: vec![vec![vec![solid(1)], vec![solid(2)], vec![solid(1)]]],
        later: vec![vec![vec![vec![dot(0, 0, 3)]]]],
        shifts: vec![vec![rule(0, &[(2, 0, 1)], &[])]],
    };
    let a = compose(&s).unwrap();
    // Frames 0, 1 and 2 each differ in the base or the hat: three slots.
    assert_eq!(a.slots.len(), 3);
}

#[test]
fn a_shifted_sprite_composes_the_same_whatever_the_rule_order() {
    let a = lead(
        2,
        2,
        &[dot(0, 0, 3)],
        vec![rule(0, &[(1, 0, 2)], &[]), rule(1, &[(1, 0, 4)], &[])],
    );
    let b = lead(
        2,
        2,
        &[dot(0, 0, 3)],
        vec![rule(1, &[(1, 0, 4)], &[]), rule(0, &[(1, 0, 2)], &[])],
    );
    assert_eq!(compose(&a).unwrap(), compose(&b).unwrap());
}

#[test]
fn a_shift_naming_what_the_sprite_lacks_is_refused() {
    let frame = lead(1, 1, &[dot(0, 0, 3)], vec![rule(0, &[(1, 0, 1)], &[])]);
    assert!(compose(&frame).is_err(), "frame 1 of one frame");
    let who = lead(1, 1, &[dot(0, 0, 3)], vec![rule(1, &[(0, 0, 1)], &[])]);
    assert!(compose(&who).is_err(), "first-part variant 1 of one");
    let except = lead(1, 1, &[dot(0, 0, 3)], vec![rule(0, &[(0, 0, 1)], &[1])]);
    assert!(compose(&except).is_err(), "hat variant 1 of one");
}
