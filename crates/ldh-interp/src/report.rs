//! What a stopped run says: each [`RunError`] and [`DebugCheck`] in words,
//! values as the source writes them (fixed point in units, not 256ths), so
//! every host prints one wording.

use std::fmt;

use ldh_tables::{Scalar, Value};

use crate::error::{DebugCheck, Limit, OverflowOp, RunError, SavProblem};

/// A raw value of type `ty` as the source writes it: `1.5` for an `fx` of
/// raw 384, `true` for a `bool` of 1.
pub(crate) fn number(raw: i64, ty: Scalar) -> String {
    match ty {
        Scalar::Bool => (raw != 0).to_string(),
        // A multiple of 1/256 is exact in an f64, and its shortest
        // round-trip spelling is its exact decimal.
        t if t.fixed() => (raw as f64 / f64::from(1u32 << t.frac())).to_string(),
        _ => raw.to_string(),
    }
}

pub(crate) fn value(v: Value) -> String {
    number(v.raw(), v.ty())
}

/// A voice as `voices` names it (04 §7a).
pub(crate) const fn voice_name(v: ldh_ir::ast::Voice) -> &'static str {
    use ldh_ir::ast::Voice;
    match v {
        Voice::Pulse1 => "pulse1",
        Voice::Pulse2 => "pulse2",
        Voice::Wave => "wave",
        Voice::Noise => "noise",
    }
}

impl DebugCheck {
    /// The check's short name, as `--json` gives it.
    pub const fn name(&self) -> &'static str {
        match self {
            DebugCheck::Narrowing(_) => "narrowing",
            DebugCheck::EnumRange { .. } => "enum_range",
            DebugCheck::DivisionByZero => "division_by_zero",
            DebugCheck::SeedZero => "seed_zero",
            DebugCheck::Overflow { .. } => "overflow",
            DebugCheck::AbsOverflow(_) => "abs_overflow",
            DebugCheck::Bounds { .. } => "bounds",
            DebugCheck::LoopBound { .. } => "loop_bound",
            DebugCheck::WaitZero => "wait_zero",
            DebugCheck::DeadActor => "dead_actor",
            DebugCheck::ProcSuspendWaits => "proc_suspend_waits",
            DebugCheck::WrappedGeneration => "wrapped_generation",
            DebugCheck::UnallowedTear => "unallowed_tear",
            DebugCheck::WriteOverBudget { .. } => "write_over_budget",
            DebugCheck::QueueFull { .. } => "queue_full",
            DebugCheck::TextOutsideMap { .. } | DebugCheck::TextPastMap { .. } => {
                "text_outside_map"
            }
            DebugCheck::BlitOutsideMap { .. } => "blit_outside_map",
            DebugCheck::FixedRowUndeclared { .. } => "fixed_row_undeclared",
            DebugCheck::TextShowsItself => "text_shows_itself",
            DebugCheck::TextTooDeep { .. } => "text_too_deep",
            DebugCheck::TextTooLong { .. }
            | DebugCheck::SayTooLong { .. }
            | DebugCheck::DrawnTooLong { .. } => "text_too_long",
            DebugCheck::SceneNotCurrent => "scene_not_current",
            DebugCheck::VoiceNotOwned { .. } => "voice_not_owned",
            DebugCheck::MapEditsOverflow { .. } => "map_edits_overflow",
            DebugCheck::CanvasInk { .. } => "canvas_ink",
            DebugCheck::CanvasStep { .. } => "canvas_step",
            DebugCheck::CameraTooFast { .. } => "camera_too_fast",
        }
    }
}

impl fmt::Display for DebugCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            DebugCheck::Narrowing(n) => write!(
                f,
                "{} does not fit {}, so the checked `as {}` stops",
                value(n.from),
                n.to,
                n.to
            ),
            DebugCheck::EnumRange { value, members } => write!(
                f,
                "{value} names no member of an enum of {members}, so the `as` stops"
            ),
            DebugCheck::DivisionByZero => f.write_str("division by zero"),
            DebugCheck::SeedZero => {
                f.write_str("`reseed` with a seed of 0, which would keep the stream at 0")
            }
            DebugCheck::Overflow {
                op,
                ty,
                a,
                b,
                wrapped,
            } => {
                let (a, b, w) = (number(a, ty), number(b, ty), number(wrapped, ty));
                match op {
                    OverflowOp::Neg => write!(f, "-{a} does not fit {ty} (the ROM gives {w})"),
                    _ => write!(
                        f,
                        "{a} {} {b} does not fit {ty} (the ROM gives {w})",
                        op.symbol()
                    ),
                }
            }
            DebugCheck::AbsOverflow(v) => write!(f, "abs({}) does not fit {}", value(v), v.ty()),
            DebugCheck::Bounds { index, len } => {
                write!(f, "index {index} is outside an array of {len}")
            }
            DebugCheck::LoopBound { max } => write!(
                f,
                "a `while … max {max}` began iteration {} since its last wait",
                u64::from(max) + 1
            ),
            DebugCheck::WaitZero => f.write_str("`wait n` with n 0"),
            DebugCheck::DeadActor => {
                f.write_str("a field read or written through an actor that is no longer live")
            }
            DebugCheck::ProcSuspendWaits => f.write_str(
                "a `suspend others` in a fn or proc would wait to issue, and a callable never waits",
            ),
            DebugCheck::WrappedGeneration => f.write_str(
                "a reference to a slot reused a multiple of 256 times, which the ROM reads as live",
            ),
            DebugCheck::UnallowedTear => f.write_str(
                "the tick's background writes did not all fit the write budget, so the screen tore outside `allow tear`",
            ),
            DebugCheck::WriteOverBudget { charge } => write!(
                f,
                "a background write is charged {charge} against the write budget, more than one frame's drain may spend"
            ),
            DebugCheck::QueueFull { bytes } => write!(
                f,
                "a background write of {bytes} queue bytes finds no room in the write queue, which holds only this tick's writes, so no drain can make room: a first scene needs a `cut` first, whose body runs with the display off and lands what it holds"
            ),
            DebugCheck::TextOutsideMap { col, row, glyphs } => write!(
                f,
                "a text of {glyphs} glyphs from cell ({col}, {row}) runs outside the hardware's tile map"
            ),
            DebugCheck::TextPastMap { col, row, cells } => write!(
                f,
                "a text of more than {cells} glyphs from cell ({col}, {row}) runs outside the hardware's tile map, which has {cells} cells"
            ),
            DebugCheck::BlitOutsideMap {
                col,
                row,
                width,
                height,
            } => write!(
                f,
                "a blit of a {width}x{height}-tile picture from cell ({col}, {row}) runs past the hardware's tile map"
            ),
            DebugCheck::FixedRowUndeclared { row } => write!(
                f,
                "a draw at row {row} is on the fixed layer, outside every row the scene declares, so it never shows"
            ),
            DebugCheck::TextShowsItself => {
                f.write_str("a stored text reaches its own place through its holes, so it would show without end")
            }
            DebugCheck::TextTooDeep { limit } => write!(
                f,
                "a stored text is shown within stored texts more than {limit} deep, past the {limit} levels a shown text may nest"
            ),
            DebugCheck::TextTooLong { cells } => write!(
                f,
                "a stored text copies more than {cells} glyphs from locals and parameters, more than a text place holds (the hardware's tile map has {cells} cells)"
            ),
            DebugCheck::DrawnTooLong { glyphs, limit } => write!(
                f,
                "a text of {glyphs} glyphs is drawn whole, past the {limit} a text drawn whole may show"
            ),
            DebugCheck::SayTooLong { limit } => write!(
                f,
                "a say or dialog shows a text of more than {limit} glyphs, the most a say or dialog may show"
            ),
            DebugCheck::SceneNotCurrent => {
                f.write_str("a scene's field is read while another scene runs, where it does not exist")
            }
            DebugCheck::VoiceNotOwned {
                ref scene,
                voice,
                call,
            } => write!(
                f,
                "scene {scene} does not own {}, which sound.{call} plays",
                voice_name(voice)
            ),
            // 08's D-MAP-EDITS-OVERFLOW wording.
            DebugCheck::CanvasInk { ink } => {
                write!(f, "ink {ink} is not one of a canvas's inks, 0 to 3")
            }
            DebugCheck::CanvasStep { step } => {
                write!(f, "`extent`'s step is {step}, not 1 or -1")
            }
            DebugCheck::MapEditsOverflow { ref map, capacity } => write!(
                f,
                "map {map} recorded {} edits; capacity {capacity}",
                u32::from(capacity) + 1
            ),
            DebugCheck::CameraTooFast { axis, line } => {
                let what = match axis {
                    ldh_target::stream::Axis::X => "column",
                    ldh_target::stream::Axis::Y => "row",
                };
                write!(
                    f,
                    "the screen showed map {what} {line} before the camera streamer had drawn it: the camera moved faster than the write budget streams"
                )
            }
        }
    }
}

impl Limit {
    /// What the limit is, in a few words.
    pub const fn what(&self) -> &'static str {
        match self {
            Limit::EveryZero => "`every 0`, which has no period",
            Limit::NegativeWait => "`wait n` with n negative",
            Limit::LiteralOverflow => "arithmetic on literals past 64 bits",
            Limit::StepBudget => "a tick ran past the step budget",
            Limit::TestStepBudget => "the test's own statements ran past the step budget",
            Limit::CountTooLarge => "a wait or every count past 4,294,967,295 ticks",
            Limit::Depth => "expressions, calls or types nested deeper than the interpreter runs",
            Limit::ConstantCycle => "a top-level constant whose value depends on itself",
        }
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Debug { tick, check } => {
                write!(f, "a debug check fired in tick {tick}: {check}")
            }
            // Between ticks: tick `tick` has not run yet.
            RunError::TestDebug { tick, check } => write!(
                f,
                "a debug check fired in the test's own statements before tick {tick}: {check}"
            ),
            RunError::Limit {
                tick,
                limit: limit @ Limit::TestStepBudget,
                at,
            } => {
                write!(f, "{} before tick {tick}", limit.what())?;
                if !at.is_empty() {
                    write!(f, ", at `{}`", one_line(at))?;
                }
                Ok(())
            }
            RunError::Limit { tick, limit, at } if at.is_empty() => {
                write!(f, "{} in tick {tick}", limit.what())
            }
            RunError::Limit { tick, limit, at } => {
                write!(f, "{} in tick {tick}, at `{}`", limit.what(), one_line(at))
            }
            // A checker defect is no construct a later interpreter runs.
            RunError::Unsupported(u) if u.is_checker_defect() => {
                write!(f, "the interpreter stopped at {}", u.what)?;
                if !u.at.is_empty() {
                    write!(f, ", at `{}`", one_line(&u.at))?;
                }
                Ok(())
            }
            RunError::Unsupported(u) if u.at.is_empty() => {
                write!(f, "the interpreter does not run {} yet", u.what)
            }
            RunError::Unsupported(u) => {
                write!(
                    f,
                    "the interpreter does not run {} yet, at `{}`",
                    u.what,
                    one_line(&u.at)
                )
            }
            RunError::BadPoke(path) => write!(f, "no traced field `{path}`"),
            RunError::KeysOpposing { tick, a, b } => {
                let code = ldh_diag::Code::KeysOpposing;
                let tick = tick.to_string();
                let args = [("a", a.word()), ("b", b.word()), ("tick", tick.as_str())];
                let message = ldh_diag::fill(code.message_template(), &args)
                    .expect("08's message fills from a, b and tick");
                write!(f, "{}: {message}", code.name())
            }
            RunError::UnknownScene { given, scenes } => write!(
                f,
                "no scene `{given}`; the game's scenes: {}",
                scenes.join(", ")
            ),
            RunError::Sav { path, problem } => {
                let stmt = format!("`sav {path:?}`");
                match problem {
                    SavProblem::Unreadable(why) => write!(f, "{stmt} loads no save: {why}"),
                    SavProblem::Size { bytes, sram } => write!(
                        f,
                        "{stmt} holds {bytes} bytes, but the game's save RAM is {sram} \
                         (`game {{ sram: {sram} }}`)"
                    ),
                    SavProblem::NoSaveRam => write!(
                        f,
                        "{stmt} loads a save, but the game declares no save RAM \
                         (`game {{ sram: … }}`)"
                    ),
                }
            }
        }
    }
}

/// `what`, then `, at `the text``, the text's first line, when there is one.
pub(crate) fn with_at(what: &str, at: &str) -> String {
    if at.is_empty() {
        what.to_owned()
    } else {
        format!("{what}, at `{}`", one_line(at))
    }
}

/// A quoted statement's first line, then `…` when it spans more, so the
/// message stays one line (07 ▸ Verbs, `ldh: CODE: message`).
fn one_line(at: &str) -> std::borrow::Cow<'_, str> {
    match at.split_once('\n') {
        None => at.into(),
        Some((first, _)) => format!("{} …", first.trim_end()).into(),
    }
}
