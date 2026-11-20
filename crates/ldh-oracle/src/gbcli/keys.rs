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
/// is held before tick 0. The held set at a tick is the last change in the
/// script's list at or before it, the interpreter's own rule (ldh-interp
/// session.rs `drive`), so an unsorted script drives both alike. Presses
/// come before releases, each in the script's button order. gbcli masks opposing directions (Down under Up,
/// Left under Right), so a script that holds both diverges from an
/// interpreter that takes the held set as given.
pub fn key_events(input: &Input) -> Vec<Vec<KeyEvent>> {
    let mut held: BTreeSet<Button> = BTreeSet::new();
    (0..input.ticks)
        .map(|tick| {
            let now: BTreeSet<Button> = match input.keys.iter().rev().find(|k| k.tick <= tick) {
                Some(k) => k.held.iter().copied().collect(),
                None => held.clone(),
            };
            let events = changes(&held, &now);
            held = now;
            events
        })
        .collect()
}

/// The events that take the buttons held from `from` to `to`, at frame 0:
/// presses before releases, each in button order.
pub(super) fn changes(from: &BTreeSet<Button>, to: &BTreeSet<Button>) -> Vec<KeyEvent> {
    let event = |b: &Button, action| KeyEvent {
        at: 0,
        button: gbcli_button(*b),
        action,
    };
    to.difference(from)
        .map(|b| event(b, KeyAction::Press))
        .chain(from.difference(to).map(|b| event(b, KeyAction::Release)))
        .collect()
}
