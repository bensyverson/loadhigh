//! The pad holds what a keyboard may press and no more: opposing D-pad
//! directions are never held together (04 ▸ 3, D-KEYS-OPPOSING).

use ldh_ir::{Button, opposing_pairs};
use ldh_player::{Pad, button_mask, buttons_of};

const ALL: [Button; 8] = [
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::Right,
    Button::Left,
    Button::Up,
    Button::Down,
];

#[test]
fn every_button_has_its_own_bit_and_a_mask_reads_back() {
    let mut seen = 0u8;
    for b in ALL {
        let m = button_mask(b);
        assert_eq!(m.count_ones(), 1, "{b:?}");
        assert_eq!(seen & m, 0, "{b:?} shares a bit");
        seen |= m;
        assert_eq!(buttons_of(m), vec![b]);
    }
    assert_eq!(seen, 0xFF);
    assert_eq!(buttons_of(0), Vec::<Button>::new());
    assert_eq!(buttons_of(0xFF).len(), 8);
}

#[test]
fn a_new_pad_holds_nothing_and_press_and_release_hold_and_let_go() {
    let mut pad = Pad::new();
    assert!(pad.held().is_empty());
    pad.press(Button::A);
    pad.press(Button::Start);
    assert_eq!(pad.held(), vec![Button::A, Button::Start]);
    assert_eq!(
        pad.mask(),
        button_mask(Button::A) | button_mask(Button::Start)
    );
    pad.release(Button::A);
    assert_eq!(pad.held(), vec![Button::Start]);
    pad.release(Button::A);
    assert_eq!(pad.held(), vec![Button::Start]);
}

#[test]
fn the_newest_of_two_opposing_directions_wins() {
    let mut pad = Pad::new();
    pad.press(Button::Left);
    pad.press(Button::Right);
    assert_eq!(pad.held(), vec![Button::Right]);
    assert!(opposing_pairs(&pad.held()).is_empty());
    // Letting the newer go gives back the one still down.
    pad.release(Button::Right);
    assert_eq!(pad.held(), vec![Button::Left]);
}

#[test]
fn the_other_axis_and_the_buttons_are_not_touched_by_the_rule() {
    let mut pad = Pad::new();
    pad.press(Button::Up);
    pad.press(Button::Left);
    pad.press(Button::B);
    pad.press(Button::Down);
    assert_eq!(pad.held(), vec![Button::B, Button::Left, Button::Down]);
}

#[test]
fn a_mask_with_opposing_bits_holds_one_of_them() {
    let mut pad = Pad::new();
    pad.set_mask(button_mask(Button::Up) | button_mask(Button::Down) | button_mask(Button::A));
    let held = pad.held();
    assert!(opposing_pairs(&held).is_empty());
    assert!(held.contains(&Button::A));
    assert_eq!(held.len(), 2);
    pad.set_mask(0);
    assert!(pad.held().is_empty());
}

#[test]
fn no_sequence_of_presses_ever_holds_an_opposing_pair() {
    // Every ordered pair of presses and releases over the four directions.
    let dirs = [Button::Up, Button::Down, Button::Left, Button::Right];
    for &a in &dirs {
        for &b in &dirs {
            for &c in &dirs {
                let mut pad = Pad::new();
                pad.press(a);
                pad.press(b);
                assert!(opposing_pairs(&pad.held()).is_empty());
                pad.release(c);
                assert!(opposing_pairs(&pad.held()).is_empty());
                pad.press(c);
                assert!(opposing_pairs(&pad.held()).is_empty());
            }
        }
    }
}
