//! The key map: which physical key is which Game Boy button. The hosts
//! translate their own key codes to [`Key`]; the decision lives here.

use ldh_ir::Button;

/// A physical key the player reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    X,
    Z,
    Enter,
    Backspace,
}

/// Every key and the button it presses, in the order `ldh play --help`
/// lists them.
pub const KEY_MAP: [(Key, Button); 8] = [
    (Key::Up, Button::Up),
    (Key::Down, Button::Down),
    (Key::Left, Button::Left),
    (Key::Right, Button::Right),
    (Key::X, Button::A),
    (Key::Z, Button::B),
    (Key::Enter, Button::Start),
    (Key::Backspace, Button::Select),
];

impl Key {
    /// The button the key presses.
    pub fn button(self) -> Button {
        KEY_MAP
            .iter()
            .find(|(k, _)| *k == self)
            .map(|(_, b)| *b)
            .expect("every key is in the map")
    }

    /// The key as the help text writes it.
    pub const fn label(self) -> &'static str {
        match self {
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::X => "X",
            Key::Z => "Z",
            Key::Enter => "Enter",
            Key::Backspace => "Backspace",
        }
    }
}
