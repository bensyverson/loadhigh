//! A run as `ldh run` and `ldh trace` make it (07 ▸ Verbs): how it starts
//! ([`RunOptions`]), the key script it plays ([`key_changes`], from gbcli's
//! own key events, so the key language cannot fork: 07 ▸ Shared types), and
//! the loop that plays it a tick at a time ([`drive`]). The host decides
//! between ticks whether to go on ([`Control`]), so the wall guard, which
//! needs a clock, stays the host's (07 ▸ Portability).

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use gbcli_protocol::{KeyAction, KeyEvent};
use ldh_ir::{Button, Input, KeyChange};

use crate::Interp;
use crate::error::RunError;
use crate::exec::STEPS_PER_TICK;

/// How a run starts and the bound each tick runs under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOptions {
    /// The scene to start in, by name; None for the program's `start`.
    pub scene: Option<String>,
    /// The default stream's state at power-on (`--rand-seed`); None for
    /// the stream's own (ldh-tables ▸ DEFAULT_SEED). Never 0: the
    /// xorshift keeps a zero state at 0 (rulings ▸ Seventy-third round 17).
    pub rand_seed: Option<NonZeroU16>,
    /// The steps one tick may run before it stops with
    /// [`crate::Limit::StepBudget`] (rulings ▸ Seventy-third round 9).
    pub step_budget: u32,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            scene: None,
            rand_seed: None,
            step_budget: STEPS_PER_TICK,
        }
    }
}

/// What the host answers after each tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Go,
    /// Stop now: the host's own bound (its wall guard) ran out.
    Stop,
}

/// How a run that met no error ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    /// Every tick of the input ran.
    Finished,
    /// The host stopped it after `ticks` ticks.
    Stopped { ticks: u32 },
}

/// A key script as the interpreter plays it: the held set at each tick it
/// changes, and the events it could not apply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub changes: Vec<KeyChange>,
    /// Events at or past the run's last tick, which no tick reads.
    pub unapplied: Vec<KeyEvent>,
}

/// The held sets `events` give over a run of `ticks` ticks. `A@10` holds A
/// from tick 10 on (each `@N` counts logic ticks, 07 ▸ Verbs), `-A@12`
/// lets it go from tick 12; events at one tick apply in script order. A
/// release of a button not held changes nothing, as on gbcli.
pub fn key_changes(events: &[KeyEvent], ticks: u32) -> Keys {
    let mut sorted: Vec<&KeyEvent> = events.iter().collect();
    // Stable, so events at one tick keep their script order.
    sorted.sort_by_key(|e| e.at);
    let mut out = Keys::default();
    let mut held: BTreeSet<Button> = BTreeSet::new();
    let mut last: BTreeSet<Button> = BTreeSet::new();
    let mut i = 0;
    while i < sorted.len() {
        let at = sorted[i].at;
        if at >= u64::from(ticks) {
            out.unapplied.extend(sorted[i..].iter().map(|e| **e));
            break;
        }
        while i < sorted.len() && sorted[i].at == at {
            let b = button(sorted[i].button);
            match sorted[i].action {
                KeyAction::Press => held.insert(b),
                KeyAction::Release => held.remove(&b),
            };
            i += 1;
        }
        if held != last {
            out.changes.push(KeyChange {
                tick: at as u32,
                held: held.iter().copied().collect(),
            });
            last.clone_from(&held);
        }
    }
    out
}

/// gbcli's button as the trace's.
fn button(b: gbcli_protocol::Button) -> Button {
    use gbcli_protocol::Button as G;
    match b {
        G::A => Button::A,
        G::B => Button::B,
        G::Select => Button::Select,
        G::Start => Button::Start,
        G::Right => Button::Right,
        G::Left => Button::Left,
        G::Up => Button::Up,
        G::Down => Button::Down,
    }
}

/// Plays `input` on `interp` from the tick it is at: before each tick its
/// held set and pokes, then the tick, then `each`, which may stop the run.
pub fn drive(
    interp: &mut Interp<'_>,
    input: &Input,
    each: &mut dyn FnMut(&Interp<'_>) -> Control,
) -> Result<RunEnd, RunError> {
    let mut held: Vec<Button> = Vec::new();
    for tick in interp.ticks()..input.ticks {
        if let Some(k) = input.keys.iter().rev().find(|k| k.tick <= tick) {
            held.clone_from(&k.held);
        }
        for g in input.pokes.iter().filter(|g| g.tick == tick) {
            for p in &g.pokes {
                interp.poke(p)?;
            }
        }
        interp.tick(&held)?;
        if each(interp) == Control::Stop {
            return Ok(RunEnd::Stopped { ticks: tick + 1 });
        }
    }
    Ok(RunEnd::Finished)
}
