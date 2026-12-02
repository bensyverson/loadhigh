//! Rows, speed and the sequencing effects, on one-channel songs whose writes
//! are worked out from hUGEDriver.asm (`tick_time`, `fx_pos_jump`,
//! `fx_pattern_break`, `fx_set_speed`).

use ldh_music::{Driver, Write};

use crate::support::{Builder, Cell, NO_NOTE, fx, note};

/// Ticks `ticks` times with no mute, each tick's writes.
fn run(b: &Builder, ticks: usize) -> Vec<Vec<Write>> {
    let mut d = Driver::new(b.song());
    (0..ticks).map(|_| d.tick(0).unwrap()).collect()
}

/// What channel 1 writes for note `n` on instrument 1 (`duty()`): the sweep,
/// duty and envelope, then the period and the trigger.
fn pulse1(n: usize) -> Vec<Write> {
    let periods = [44u16, 156, 262, 363, 457, 547];
    let p = periods[n];
    vec![
        (0xFF10, 0x08),
        (0xFF11, 0x80),
        (0xFF12, 0xF0),
        (0xFF13, p as u8),
        (0xFF14, 0x80 | (p >> 8) as u8),
    ]
}

#[test]
fn a_note_writes_its_instrument_then_its_period_on_tick_zero() {
    let b = Builder::new().at(0, 0, note(0, 1));
    let w = run(&b, 7);
    assert_eq!(w[0], pulse1(0));
    assert!(w[1..].iter().all(Vec::is_empty), "{w:x?}");
}

#[test]
fn a_row_lasts_ticks_per_row_ticks() {
    let mut b = Builder::new()
        .at(0, 0, note(0, 1))
        .at(0, 1, note(1, 1))
        .at(0, 2, note(2, 1));
    b.ticks_per_row = 2;
    let w = run(&b, 7);
    assert_eq!(w[0], pulse1(0));
    assert_eq!(w[2], pulse1(1));
    assert_eq!(w[4], pulse1(2));
    for t in [1, 3, 5, 6] {
        assert!(w[t].is_empty(), "tick {t}: {:x?}", w[t]);
    }
}

#[test]
fn fxx_changes_the_speed_at_once_so_the_row_it_is_on_is_shorter() {
    // F03 on row 0 of a six-tick song: row 0 ends on tick 3, not 6.
    let b = Builder::new()
        .at(
            0,
            0,
            Cell {
                effect: 0xF03,
                ..note(0, 1)
            },
        )
        .at(0, 1, note(1, 1));
    let w = run(&b, 6);
    assert_eq!(w[0], pulse1(0));
    assert_eq!(w[3], pulse1(1));
}

#[test]
fn dxx_breaks_to_row_xx_minus_one_of_the_next_order() {
    // D05 on row 0 with one-tick rows: the next row is 4, not 1.
    let mut b = Builder::new()
        .at(0, 0, fx(0xD05))
        .at(0, 1, note(0, 1))
        .at(0, 4, note(1, 1));
    b.ticks_per_row = 1;
    let w = run(&b, 3);
    assert!(w[0].is_empty());
    assert_eq!(w[1], pulse1(1), "row 4, not row 1");
    assert!(w[2].is_empty());
}

#[test]
fn bxx_jumps_to_the_order_xx_minus_one_at_its_first_row() {
    // B02 on order 0's row 0: the next tick plays order 1's row 0.
    let mut b = Builder::new();
    b.patterns = vec![Vec::new(); 8];
    b.patterns[0].push((0, fx(0xB02)));
    b.patterns[4].push((0, note(5, 1)));
    b.orders = vec![[0, 1, 2, 3], [4, 5, 6, 7]];
    b.ticks_per_row = 1;
    let w = run(&b, 3);
    assert!(w[0].is_empty());
    assert_eq!(w[1], pulse1(5));
}

#[test]
fn the_song_loops_to_its_first_order_after_the_last_row() {
    let mut b = Builder::new().at(0, 0, note(0, 1));
    b.ticks_per_row = 1;
    let w = run(&b, 66);
    assert_eq!(w[0], pulse1(0));
    assert!(w[1..64].iter().all(Vec::is_empty));
    assert_eq!(w[64], pulse1(0), "row 0 again after 64 rows");
}

#[test]
fn a_zero_speed_is_256_ticks() {
    let mut b = Builder::new().at(0, 0, note(0, 1)).at(0, 1, note(1, 1));
    b.ticks_per_row = 0;
    let w = run(&b, 258);
    assert_eq!(w[0], pulse1(0));
    assert!(w[1..256].iter().all(Vec::is_empty));
    assert_eq!(w[256], pulse1(1));
}

#[test]
fn restart_starts_the_song_over_and_clears_the_mute_mask() {
    let b = Builder::new().at(0, 0, note(0, 1)).at(0, 1, note(1, 1));
    let mut d = Driver::new(b.song());
    for _ in 0..7 {
        d.tick(0).unwrap();
    }
    d.restart();
    assert_eq!(d.tick(0).unwrap(), pulse1(0));
}

#[test]
fn a_cell_with_no_note_and_no_effect_writes_nothing() {
    let b = Builder::new().at(
        0,
        0,
        Cell {
            note: NO_NOTE,
            ..note(0, 1)
        },
    );
    let w = run(&b, 6);
    assert!(w.iter().all(Vec::is_empty), "{w:x?}");
}
