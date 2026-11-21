//! Review rv224 of 9eff0682: `Input::first_opposing`'s boundary shapes,
//! held to the sweep it replaced (`Input::opposing_ticks`): a change past
//! the run's end is never read, and among changes at one tick the
//! greatest index wins, as the interpreter's `drive` reads it.

use ldh_ir::{Button, Input, KeyChange};

fn input(ticks: u32, keys: Vec<(u32, Vec<Button>)>) -> Input {
    Input {
        ticks,
        keys: keys.into_iter().map(KeyChange::from).collect(),
        pokes: Vec::new(),
    }
}

#[track_caller]
fn agrees(i: &Input) {
    assert_eq!(
        i.first_opposing(),
        i.opposing_ticks().first().copied(),
        "{i:?}"
    );
}

/// A change past the run's last tick is never read: no pair, as the sweep
/// (bounded by the ticks) reads none.
#[test]
fn a_pair_past_the_runs_end_is_none_as_the_sweep_is() {
    let i = input(2, vec![(5, vec![Button::Up, Button::Down])]);
    agrees(&i);
    assert_eq!(i.first_opposing(), None);
}

/// Two changes at one tick: the greater index wins (the later in the
/// list), so a clearing change at the same tick as the pair's holds none.
#[test]
fn the_greatest_index_of_one_tick_wins_as_the_sweep_reads_it() {
    let pair = input(
        4,
        vec![(1, vec![Button::Up]), (1, vec![Button::Up, Button::Down])],
    );
    agrees(&pair);
    assert_eq!(pair.first_opposing().map(|o| o.tick), Some(1));

    let cleared = input(
        4,
        vec![(1, vec![Button::Up, Button::Down]), (1, vec![Button::Up])],
    );
    agrees(&cleared);
    assert_eq!(cleared.first_opposing(), None);
}

/// A pair a middle change introduces is found at that change's tick,
/// though a later change clears it.
#[test]
fn a_pair_a_middle_change_introduces_is_found_before_the_clearing_change() {
    let i = input(
        6,
        vec![
            (0, vec![Button::A]),
            (3, vec![Button::Left, Button::Right]),
            (5, vec![]),
        ],
    );
    agrees(&i);
    assert_eq!(i.first_opposing().map(|o| o.tick), Some(3));
}
