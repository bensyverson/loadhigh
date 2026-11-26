//! A run as `ldh run` and `ldh trace` make it (07 ▸ Verbs): how it starts
//! ([`RunOptions`]), the key script it plays ([`key_changes`], from gbcli's
//! own key events, so the key language cannot fork: 07 ▸ Shared types), and
//! the loop that plays it a tick at a time ([`drive`]). The host decides
//! between ticks whether to go on ([`Control`]), so the wall guard, which
//! needs a clock, stays the host's (07 ▸ Portability).

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use gbcli_protocol::{KeyAction, KeyEvent};
use ldh_check::Checked;
use ldh_ir::{Button, Input, KeyChange, TraceRecord};

use crate::Interp;
use crate::change::Placement;
use crate::error::RunError;
use crate::exec::STEPS_PER_TICK;
use crate::wlog::TraceShape;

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
    /// The save memory at power-on, a `.sav` image (05 ▸ Save/SRAM), as a
    /// battery keeps it; None for none.
    pub battery: Option<Vec<u8>>,
    /// The glyphs the program's texts show, handed by the host
    /// ([`ldh_ir::sav::save_glyphs`]): a restore maps a saved text's codes
    /// back through them (05 ▸ Save/SRAM), a named glyph as itself.
    /// `ldh run` and `ldh test` hand them; None keeps every code, which no
    /// same-build save can make differ, but draws a restored scalar past
    /// the BMP as its Private Use stand-in.
    pub save_glyphs: Option<Vec<ldh_ir::ast::Glyph>>,
    /// The records carry every array's elements, `name[i]` (TraceShape's
    /// `arrays`): `ldh run --state` shows them.
    pub arrays: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            scene: None,
            rand_seed: None,
            step_budget: STEPS_PER_TICK,
            battery: None,
            save_glyphs: None,
            arrays: false,
        }
    }
}

/// The ticks a run runs when its host names none (`ldh run` with no
/// `--logic-ticks`), as gbcli gives a run with no budget 600 frames.
pub const DEFAULT_LOGIC_TICKS: u32 = 600;

/// What the host answers after each tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Go,
    /// Stop before the next tick: the host's own bound (its wall guard)
    /// ran out. After the last tick it stops nothing: the run finished.
    Stop,
}

/// What a run or a test run answers, for the host to map to its exit
/// (07 ▸ Verbs: 0, 1, or 3 told apart by code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict<'r> {
    /// Every tick ran, or every test passed or is rom-only.
    Holds,
    /// A debug check stopped the run, or a test failed or stopped.
    No,
    /// A tick, or a test's own statements, ran past the step budget:
    /// reproducible. `test` names the test it ended.
    StepBudget {
        error: &'r RunError,
        test: Option<&'r str>,
    },
    /// The host's guard stopped it after `ticks` ticks: not reproducible.
    WallGuard { ticks: u32, test: Option<&'r str> },
    /// A test's key script held opposing directions together
    /// (D-KEYS-OPPOSING): the test is wrong, not the game. `test` names it.
    BadKeys {
        error: &'r RunError,
        test: Option<&'r str>,
    },
}

/// The first tick at which `input`'s key script holds two opposing
/// directions, as the error every verb refuses it with (D-KEYS-OPPOSING,
/// 04 §3). [`play`] and [`drive`] still run such a script, phase 1 reading
/// the pair as neither: the refusal is the host's, at the key script's
/// door, so a frozen trace that holds a pair stays reproducible.
pub fn refuse_opposing(input: &Input) -> Result<(), RunError> {
    match input.first_opposing() {
        Some(o) => Err(RunError::KeysOpposing {
            tick: o.tick,
            a: o.a,
            b: o.b,
        }),
        None => Ok(()),
    }
}

/// What a run's end answers. A debug check is a no unless `allow_debug`;
/// an error that is neither a debug check nor the step budget (a
/// construct not run yet, a scene not declared) is no verdict, and comes
/// back for the host to report.
pub fn run_verdict(
    end: &Result<RunEnd, RunError>,
    allow_debug: bool,
) -> Result<Verdict<'_>, &RunError> {
    match end {
        Ok(RunEnd::Finished) => Ok(Verdict::Holds),
        Ok(RunEnd::Stopped { ticks }) => Ok(Verdict::WallGuard {
            ticks: *ticks,
            test: None,
        }),
        Err(RunError::Debug { .. }) if allow_debug => Ok(Verdict::Holds),
        Err(RunError::Debug { .. }) => Ok(Verdict::No),
        Err(e) if e.is_step_budget() => Ok(Verdict::StepBudget {
            error: e,
            test: None,
        }),
        Err(e) => Err(e),
    }
}

/// A run from power-on as [`play`] leaves it: what ran, and how it
/// ended. Whatever ended it, the ticks before the end and the state they
/// left are kept, for the host to print beside its verdict.
pub struct Session<'a> {
    /// The program as the run left it; None when power-on stopped it,
    /// before any tick ran. After a stop part way through a tick it holds
    /// that tick's partial world, which [`Session::record`] never shows.
    pub interp: Option<Interp<'a>>,
    /// How the run ended.
    pub end: Result<RunEnd, RunError>,
    /// The scene power-on began in.
    start_scene: &'a str,
    /// The state at the last tick boundary the run crossed whole.
    last: Option<TraceRecord>,
}

impl<'a> Session<'a> {
    /// What the run's end answers ([`run_verdict`]): a debug check at
    /// power-on is a no unless `allow_debug`, as a tick's is.
    pub fn verdict(&self, allow_debug: bool) -> Result<Verdict<'_>, &RunError> {
        run_verdict(&self.end, allow_debug)
    }

    /// The run's warnings, whatever ended it ([`Interp::warnings`]); none
    /// when power-on stopped it.
    pub fn warnings(&self) -> &[ldh_diag::Diagnostic] {
        self.interp.as_ref().map_or(&[], Interp::warnings)
    }

    /// The ticks that ran to their end.
    pub fn ticks(&self) -> u32 {
        self.interp.as_ref().map_or(0, Interp::ticks)
    }

    /// The scene of [`Session::record`]'s state, or the one power-on began
    /// in when it stopped.
    pub fn scene(&self) -> &str {
        self.last.as_ref().map_or(self.start_scene, |r| &r.scene)
    }

    /// The compared state at the last tick boundary, whatever stopped the
    /// run (07 Revision 34): the last whole tick's record, the one a trace
    /// of the run ends with, or power-on's when no tick ran whole. A tick
    /// stopped part way (a debug check, the step budget, a construct not
    /// run yet) is never shown, as power-on stopped part way gives None.
    pub fn record(&self) -> Option<&TraceRecord> {
        self.last.as_ref()
    }
}

/// Starts `checked` as `options` say and plays `input` on it ([`drive`]).
/// An error before power-on (a program the interpreter refuses, a scene
/// not declared) is the Err: nothing ran. From power-on on, every end is
/// a [`Session`].
pub fn play<'a>(
    checked: &'a Checked<'a>,
    options: &RunOptions,
    input: &Input,
    each: &mut dyn FnMut(&Interp<'_>) -> Control,
) -> Result<Session<'a>, RunError> {
    play_placed(checked, options, Placement::default(), input, each)
}

/// [`play`] with the placement's tables a host made (change.rs ▸
/// Placement), given before the first tick.
pub fn play_placed<'a>(
    checked: &'a Checked<'a>,
    options: &RunOptions,
    placement: Placement,
    input: &Input,
    each: &mut dyn FnMut(&Interp<'_>) -> Control,
) -> Result<Session<'a>, RunError> {
    let ready = Interp::ready(checked, options)?;
    let start_scene = ready.scene();
    Ok(match ready.power_on() {
        Err(e) => Session {
            interp: None,
            end: Err(e),
            start_scene,
            last: None,
        },
        Ok(mut interp) => {
            interp.set_placement(placement);
            if options.arrays {
                interp.set_shape(TraceShape {
                    arrays: true,
                    ..TraceShape::default()
                });
            }
            // Each boundary's state is copied as it is crossed, since a
            // tick that stops part way has already overwritten the world;
            // its record, with names and lines, is built once, at the end.
            let mut last = interp.snapshot();
            let end = drive(&mut interp, input, &mut |i| {
                i.snapshot_into(&mut last);
                each(i)
            });
            let last = interp.record_of(&last);
            Session {
                interp: Some(interp),
                end,
                start_scene,
                last: Some(last),
            }
        }
    })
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
/// held set and pokes, then the tick, then `each`, which may stop the run
/// before the next tick; a stop after the last tick finishes it (review
/// rv72: the host's time ran out with no tick left to stop).
pub fn drive<'a>(
    interp: &mut Interp<'a>,
    input: &Input,
    each: &mut dyn FnMut(&Interp<'a>) -> Control,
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
        if each(interp) == Control::Stop && tick + 1 < input.ticks {
            return Ok(RunEnd::Stopped { ticks: tick + 1 });
        }
    }
    Ok(RunEnd::Finished)
}
