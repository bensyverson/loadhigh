//! The key map names each button once.

use ldh_ir::Button;
use ldh_player::{KEY_MAP, Key};

#[test]
fn every_button_has_exactly_one_key_and_every_key_one_button() {
    for b in [
        Button::A,
        Button::B,
        Button::Select,
        Button::Start,
        Button::Right,
        Button::Left,
        Button::Up,
        Button::Down,
    ] {
        assert_eq!(KEY_MAP.iter().filter(|(_, mapped)| *mapped == b).count(), 1);
    }
    for (i, (k, _)) in KEY_MAP.iter().enumerate() {
        assert!(KEY_MAP[i + 1..].iter().all(|(other, _)| other != k));
    }
}

#[test]
fn arrows_are_the_dpad_and_the_rest_is_documented() {
    assert_eq!(Key::Left.button(), Button::Left);
    assert_eq!(Key::Right.button(), Button::Right);
    assert_eq!(Key::Up.button(), Button::Up);
    assert_eq!(Key::Down.button(), Button::Down);
    assert_eq!(Key::X.button(), Button::A);
    assert_eq!(Key::Z.button(), Button::B);
    assert_eq!(Key::Enter.button(), Button::Start);
    assert_eq!(Key::Backspace.button(), Button::Select);
    assert_eq!(Key::Backspace.label(), "Backspace");
}
