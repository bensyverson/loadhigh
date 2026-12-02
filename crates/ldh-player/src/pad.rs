//! The buttons a host holds, with the D-pad's opposing rule.

use ldh_ir::Button;

/// Every button, in the order that gives each its bit.
const BUTTONS: [Button; 8] = [
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::Right,
    Button::Left,
    Button::Up,
    Button::Down,
];

/// The two opposing pairs, as bits: a pad cannot press both of either.
const OPPOSING: [(Button, Button); 2] = [(Button::Up, Button::Down), (Button::Left, Button::Right)];

fn bit(b: Button) -> usize {
    BUTTONS
        .iter()
        .position(|x| *x == b)
        .expect("every button is listed")
}

/// The bit a button has in a mask: A is 1, B 2, Select 4, Start 8, Right
/// 16, Left 32, Up 64 and Down 128.
pub fn button_mask(b: Button) -> u8 {
    1 << bit(b)
}

/// The buttons a mask holds, in [`Button`]'s order.
pub fn buttons_of(mask: u8) -> Vec<Button> {
    BUTTONS
        .iter()
        .copied()
        .filter(|b| mask & button_mask(*b) != 0)
        .collect()
}

/// The keys a host has down, and the buttons the pad holds for them.
///
/// A keyboard can press Left and Right together and a D-pad cannot; the
/// interpreter reads such a pair as neither, and `ldh run` refuses a key
/// script that holds one (04 ▸ 3, D-KEYS-OPPOSING). The pad holds the
/// direction pressed last, and gives the other back when it is let go.
#[derive(Clone, Debug, Default)]
pub struct Pad {
    down: u8,
    /// When each button was last pressed, by the pad's own count.
    pressed_at: [u32; 8],
    clock: u32,
}

impl Pad {
    pub fn new() -> Self {
        Pad::default()
    }

    /// A key for `b` goes down; pressing a held button changes nothing.
    pub fn press(&mut self, b: Button) {
        let m = button_mask(b);
        if self.down & m == 0 {
            self.down |= m;
            self.clock += 1;
            self.pressed_at[bit(b)] = self.clock;
        }
    }

    /// A key for `b` comes up.
    pub fn release(&mut self, b: Button) {
        self.down &= !button_mask(b);
    }

    /// The keys down are exactly `mask`'s buttons; the ones newly down
    /// count as pressed in [`Button`]'s order.
    pub fn set_mask(&mut self, mask: u8) {
        for b in BUTTONS {
            if mask & button_mask(b) != 0 {
                self.press(b);
            } else {
                self.release(b);
            }
        }
    }

    /// The mask of what the pad holds.
    pub fn mask(&self) -> u8 {
        let mut mask = self.down;
        for (a, b) in OPPOSING {
            if mask & button_mask(a) != 0 && mask & button_mask(b) != 0 {
                let older = if self.pressed_at[bit(a)] < self.pressed_at[bit(b)] {
                    a
                } else {
                    b
                };
                mask &= !button_mask(older);
            }
        }
        mask
    }

    /// What the pad holds, in [`Button`]'s order: the game's `held` set.
    pub fn held(&self) -> Vec<Button> {
        buttons_of(self.mask())
    }
}
