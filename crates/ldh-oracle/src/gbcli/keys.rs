//! A key script as gbcli key events, one tick at a time.

use std::collections::BTreeSet;

use gbcli_protocol::{KeyAction, KeyEvent};
use ldh_ir::{Button, Input};

fn gbcli_button(b: Button) -> gbcli_protocol::Button {
    use gbcli_protocol::Button as G;
    match b {
        Button::A => G::A,
        Button::B => G::B,
        Button::Select => G::Select,
        Button::Start => G::Start,
        Button::Right => G::Right,
        Button::Left => G::Left,
        Button::Up => G::Up,
        Button::Down => G::Down,
    }
}

/// Each tick's key changes against the tick before, as gbcli events at
/// frame 0 of that tick's run: one list per tick of `input.ticks`. Nothing
/// is held before tick 0. Presses come before releases, each in the
/// script's button order. gbcli masks opposing directions (Down under Up,
/// Left under Right), so a script that holds both diverges from an
/// interpreter that takes the held set as given.
pub fn key_events(input: &Input) -> Vec<Vec<KeyEvent>> {
    let mut held: BTreeSet<Button> = BTreeSet::new();
    let mut changes = input.keys.iter().peekable();
    (0..input.ticks)
        .map(|tick| {
            let mut now = held.clone();
            while let Some(c) = changes.next_if(|c| c.tick <= tick) {
                now = c.held.iter().copied().collect();
            }
            let event = |b: &Button, action| KeyEvent {
                at: 0,
                button: gbcli_button(*b),
                action,
            };
            let events = now
                .difference(&held)
                .map(|b| event(b, KeyAction::Press))
                .chain(held.difference(&now).map(|b| event(b, KeyAction::Release)))
                .collect();
            held = now;
            events
        })
        .collect()
}
