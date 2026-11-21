//! Review rv199 of c2c92a3c: `Input::opposing_ticks` against the held
//! set the interpreter's `drive` picks at each tick (ldh-interp session.rs
//! ▸ drive: the last change in list order whose tick is at or before it),
//! on scripts whose changes share ticks and come out of tick order.

use ldh_ir::{Button, Input, KeyChange, Opposing, opposing_pairs};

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

/// drive's choice, written out tick by tick.
fn by_drive(input: &Input) -> Vec<Opposing> {
    let mut held: Vec<Button> = Vec::new();
    let mut out = Vec::new();
    for tick in 0..input.ticks {
        if let Some(k) = input.keys.iter().rev().find(|k| k.tick <= tick) {
            held.clone_from(&k.held);
        }
        out.extend(
            opposing_pairs(&held)
                .into_iter()
                .map(|(a, b)| Opposing { tick, a, b }),
        );
    }
    out
}

#[test]
fn rv199_opposing_ticks_agree_with_drive_on_shuffled_scripts() {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for _ in 0..5000 {
        let ticks = next(12) as u32;
        let changes = next(7) as usize;
        let keys: Vec<KeyChange> = (0..changes)
            .map(|_| {
                let tick = next(14) as u32;
                let held: Vec<Button> = BUTTONS.into_iter().filter(|_| next(3) == 0).collect();
                KeyChange::from((tick, held))
            })
            .collect();
        let input = Input {
            ticks,
            keys,
            pokes: Vec::new(),
        };
        assert_eq!(input.opposing_ticks(), by_drive(&input), "{input:?}");
        // The refusal asks only for the first, which walks the changes, not
        // the ticks.
        assert_eq!(
            input.first_opposing(),
            input.opposing_ticks().first().copied(),
            "{input:?}"
        );
    }
}
