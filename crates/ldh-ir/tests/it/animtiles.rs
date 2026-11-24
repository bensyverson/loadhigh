//! The shared `animtiles` schedule (04 §7 ▸ Background tile animation,
//! Rate and offset; The stagger, worked): the offsets the rule gives in
//! the design's worked cases, and a runner that steps on the ticks and to
//! the frames the closed form `(s + o) mod N = 0`, frame ⌊(s + o) / N⌋ mod
//! n gives.

use ldh_ir::animtiles::{Decl, FrameWrite, Runner, offsets};
use ldh_ir::ast::AssetId;

#[test]
fn every_6_beside_every_12_takes_offsets_0_and_1_in_either_source_order() {
    assert_eq!(offsets(&[6, 12]), vec![0, 1]);
    assert_eq!(offsets(&[12, 6]), vec![1, 0]);
}

#[test]
fn three_every_16_take_0_1_2_in_source_order() {
    assert_eq!(offsets(&[16, 16, 16]), vec![0, 1, 2]);
}

#[test]
fn the_09_example_cascade_flame_waves_take_0_1_2() {
    // waves (16), cascade (4), flame (6) in source order: numbered by rate
    // cascade, flame, waves.
    assert_eq!(offsets(&[16, 4, 6]), vec![2, 0, 1]);
}

#[test]
fn rate_order_gives_every_4_4_2_no_collision() {
    // The every 2 is numbered first, o = 0; the every 4s take o = 1 and 3.
    assert_eq!(offsets(&[4, 4, 2]), vec![1, 3, 0]);
}

#[test]
fn every_4_4_6_leaves_the_6_sharing_a_tick_with_the_first_4() {
    assert_eq!(offsets(&[4, 4, 6]), vec![0, 1, 0]);
}

#[test]
fn one_declaration_has_offset_0_and_a_rate_of_1_is_fine() {
    assert_eq!(offsets(&[9]), vec![0]);
    assert_eq!(offsets(&[1, 1]), vec![0, 0]);
    assert!(offsets(&[]).is_empty());
}

fn decl(every: u8, offset: u8, lists: &[&[u16]]) -> Decl {
    Decl {
        asset: AssetId(0),
        tileset: AssetId(0),
        every,
        offset,
        lists: lists.iter().map(|l| l.to_vec()).collect(),
    }
}

fn write(base: u16, frame: u16) -> FrameWrite {
    FrameWrite {
        tileset: AssetId(0),
        base,
        frame,
    }
}

#[test]
fn a_reset_writes_every_bases_frame_0() {
    let mut r = Runner::new(vec![
        decl(4, 0, &[&[3, 4], &[5, 6]]),
        decl(6, 1, &[&[9, 8]]),
    ]);
    assert_eq!(r.reset(), vec![write(3, 3), write(5, 5), write(9, 9)]);
}

#[test]
fn the_runner_steps_on_the_ticks_the_closed_form_names() {
    for (every, offset, frames) in [
        (4u8, 0u8, 3usize),
        (6, 1, 2),
        (16, 2, 4),
        (1, 0, 2),
        (7, 6, 5),
    ] {
        let list: Vec<u16> = (10..10 + frames as u16).collect();
        let mut r = Runner::new(vec![decl(every, offset, &[&list])]);
        r.reset();
        for s in 1u32..400 {
            let got = r.step();
            let steps = (s + u32::from(offset)) % u32::from(every) == 0;
            if !steps {
                assert!(got.is_empty(), "every {every} o {offset}: a write at {s}");
                continue;
            }
            let frame = ((s + u32::from(offset)) / u32::from(every)) as usize % frames;
            assert_eq!(
                got,
                vec![write(10, list[frame])],
                "every {every} o {offset}: tick {s}"
            );
        }
    }
}

#[test]
fn a_frame_the_same_kind_as_the_one_before_writes_nothing() {
    // (fire1, fire1, fire2): the first step shows fire1 again.
    let mut r = Runner::new(vec![decl(2, 0, &[&[1, 1, 2]])]);
    r.reset();
    assert!(r.step().is_empty(), "tick 1");
    assert!(r.step().is_empty(), "tick 2 holds fire1");
    r.step();
    assert_eq!(r.step(), vec![write(1, 2)], "tick 4 shows fire2");
}

#[test]
fn a_tick_that_steps_two_declarations_writes_in_source_order_bases_in_list_order() {
    let mut r = Runner::new(vec![
        decl(2, 0, &[&[1, 2], &[3, 4]]),
        decl(2, 0, &[&[5, 6]]),
    ]);
    r.reset();
    r.step();
    assert_eq!(
        r.step(),
        vec![write(1, 2), write(3, 4), write(5, 6)],
        "both step at tick 2"
    );
}

#[test]
fn a_second_reset_restarts_the_count() {
    let mut r = Runner::new(vec![decl(3, 1, &[&[1, 2]])]);
    r.reset();
    assert!(r.step().is_empty());
    assert_eq!(r.step(), vec![write(1, 2)], "first step at N - o = 2");
    r.reset();
    assert!(r.step().is_empty());
    assert_eq!(r.step(), vec![write(1, 2)], "from tick 0 again");
}
