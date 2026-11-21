//! A key script's opposing directions (04 ▸ 3, D-KEYS-OPPOSING), ported
//! from S2's retired test_interp_keys.py ▸ KeysOpposing: the held set holds
//! until the next change, so a pair is reported at every tick it lasts.

use ldh_ir::{Button, Input, KeyChange, Opposing, opposing_pairs};

fn script(ticks: u32, keys: &[(u32, &[Button])]) -> Input {
    Input {
        ticks,
        keys: keys
            .iter()
            .map(|(t, held)| KeyChange::from((*t, held.to_vec())))
            .collect(),
        pokes: Vec::new(),
    }
}

fn at(tick: u32, a: Button, b: Button) -> Opposing {
    Opposing { tick, a, b }
}

#[test]
fn the_ticks_and_pairs_of_a_script_are_listed() {
    use Button::{A, Down, Left, Right, Up};
    let s = script(
        4,
        &[
            (0, &[Up]),
            (1, &[Up, Down]),
            (2, &[Left, Right, A]),
            (3, &[Down]),
        ],
    );
    assert_eq!(s.opposing_ticks(), [at(1, Up, Down), at(2, Left, Right)]);
}

#[test]
fn a_pair_lasts_until_the_next_change_and_stops_at_the_last_tick() {
    use Button::{Down, Up};
    let s = script(4, &[(1, &[Up, Down]), (3, &[Up])]);
    assert_eq!(s.opposing_ticks(), [at(1, Up, Down), at(2, Up, Down)]);
    // A change at or past the last tick is never held.
    let late = script(4, &[(4, &[Up, Down])]);
    assert_eq!(late.opposing_ticks(), []);
}

#[test]
fn a_script_with_no_opposing_pair_has_none_even_with_several_keys_at_once() {
    use Button::{A, Down, Left, Right, Start, Up};
    let s = script(
        600,
        &[
            (0, &[Right, A]),
            (10, &[Up, Left, Start]),
            (20, &[Down, A]),
            (30, &[]),
        ],
    );
    assert_eq!(s.opposing_ticks(), []);
}

#[test]
fn a_mash_that_holds_up_with_down_lists_only_that_pair() {
    use Button::{A, Down, Start, Up};
    let s = script(
        6,
        &[
            (0, &[]),
            (1, &[Up]),
            (2, &[Down]),
            (3, &[Up, Down]),
            (4, &[A]),
            (5, &[Start, Up]),
        ],
    );
    let got = s.opposing_ticks();
    assert_eq!(got, [at(3, Up, Down)]);
}

#[test]
fn both_pairs_at_one_tick_are_both_listed_up_down_first() {
    use Button::{Down, Left, Right, Up};
    assert_eq!(
        opposing_pairs(&[Right, Left, Down, Up]),
        [(Up, Down), (Left, Right)]
    );
    assert_eq!(opposing_pairs(&[Up, Left]), []);
}

#[test]
fn a_button_is_written_as_the_key_grammar_writes_it() {
    let words: Vec<&str> = [
        Button::A,
        Button::B,
        Button::Select,
        Button::Start,
        Button::Right,
        Button::Left,
        Button::Up,
        Button::Down,
    ]
    .iter()
    .map(|b| b.word())
    .collect();
    assert_eq!(
        words,
        ["a", "b", "select", "start", "right", "left", "up", "down"]
    );
}
