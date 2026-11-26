//! The properties one program is judged by.
//!
//! What each reads, and how it keeps clear of programs that are refused or
//! not runnable yet on purpose:
//!
//! - (1) Runs: only a program today's checker accepts (no error). Its
//!   `Checked::runnable` must be Some; then ldh-interp runs it for [`TICKS`]
//!   ticks of a fixed input, unless it has no `start` (a module). A debug
//!   check or a [`ldh_interp::Limit`] is the program's or a documented
//!   bound, and an Unsupported naming a construct of [`NOT_YET_BUILT`] or
//!   [`RUN_TIME_BOUNDS`] is documented as not built; any other Unsupported
//!   and any panic, in the checker or the interpreter, is a failure.
//! - (2) TypedAst: the typed AST of every program, a refused one's Error
//!   nodes poison and an accepted one holding none ([`crate::typed_ast`]).
//!
//! A third property, Agree (today's checker and the elaborator give the
//! same judge codes), was retired once the checker took every judge-owned
//! code from the elaborator (83392276): the two no longer both exist.

use std::panic::{AssertUnwindSafe, catch_unwind};

use ldh_check::core_lang::debug::elaborated;
use ldh_diag::{Code, Severity};
use ldh_interp::{Interp, RunError, Unsupported};
use ldh_ir::Button;
use ldh_syntax::Parse;

use crate::key::{Names, digits_out, line_class};

/// Which property a failure breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Property {
    /// (1) An accepted program has a typed AST and runs.
    Runs,
    /// (2) The typed AST keeps part 12's guarantees.
    TypedAst,
}

/// One property broken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub property: Property,
    /// What groups failures as one defect: the property and its reason's
    /// class, the same across seeds and programs ([`crate::key`]).
    pub key: String,
    /// The particulars of this one.
    pub detail: String,
}

/// The constructs ldh-interp names when it stops on something it does not
/// run yet, each documented as not built (stage C, part 2, or a bare
/// phrase its message wraps in "the interpreter does not run … yet"), so a
/// stop on one is no failure. Every other Unsupported is, ldh-interp's
/// defect stop ([`ldh_interp::MISTYPED`]) among them. An approximation: the
/// general "this statement" / "a read of this name" stops are ldh-interp's arms for
/// the variants it does not run, which a dispatch bug that sends a variant
/// to the wrong arm would reach too; those arms list their variants, and a
/// variant dispatched elsewhere stops as MISTYPED (leaf kiPEIG).
pub const NOT_YET_BUILT: &[&str] = &[
    "a task call (stage C)",
    "an `await` (stage C)",
    // Leaf JOXGM2: a `double` map's `settile`, a text hole
    // other than an integer, a bare map's cells, and a named point's cell,
    // which no part gives a tile (question 434; 435's stop went with
    // D-ANIM-NO-EVERY). Leaf x8F39B split the `settile` stop in three, and added a streamed map's legend spawns:
    // a ROM map's `settile` is D-MAP-NEEDS-STORAGE's, which the checker
    // does not build yet.
    "a `settile` on a map that declares neither `ram` nor `edits`",
    "a `settile` on a `double` map (the `double` lane)",
    // Leaf AbmTcU: a blit on a `double` map (question 450). One past the
    // hardware map's edge is a debug check (question 573 (a)).
    "a blit on a `double` map (the `double` lane)",
    // Leaf 2fr9u5 built the camera streamer and the `edits` log; these
    // are its stops (question 80 (4); a `ram` map's ring is built, leaf
    // MbIu2X, its spawn points not). Leaf bYN2dj built rows, taller
    // maps and the split (questions 728 and 729), and `clear_edits`, whose
    // stops beside `settile`'s are D-MAP-NEEDS-STORAGE's and the `double`
    // lane's.
    "the camera streamer's spawn points in a `ram` map larger than the screen, which the streamer of a shadow does not make (question 80 (4))",
    "the camera streamer's ring for a `double` map",
    // Leaf x8HiA1: a `cell 16` `edits` map past the hardware map is refused
    // at its declaration, by the lowering's name (ldh-interp model.rs); one
    // the hardware map holds runs (leaf DDhKVq).
    "a `cell 16` `edits` map past the hardware map (the camera streamer's ring)",
    "a `clear_edits` on a map that declares no `edits N` log",
    "a `clear_edits` on a `double` map (the `double` lane)",
    "a text hole of this type",
    "a map whose cells the typed AST does not hold",
    "a named point's map cell, which has no tile kind (question 434)",
    "a built-in with an inout argument",
    "a call statement of a task",
    "a built-in called as a statement",
    // Leaf OJJ2C7: the built-in waits run; these are their stops
    // (questions 495 and 498).
    "a say or dialog in a scene with no message box, which the checker does not refuse (question 495)",
    // Leaf zjIUwe: a declared fixed font runs; a variable one is the next
    // leaf's (Wd6vYo).
    "a text in a variable font (its renderer is not built)",
    // Leaf LWnTB7: a stored text (03 ▸ Templates) runs; these are its
    // stops where the design is silent, and `any`/`all` over a set the
    // interpreter does not walk yet. A text that shows itself is a debug
    // check since leaf 1D14qx (rulings ▸ Ninety-second round 2), and so is
    // a store copying past a text place's glyph buffer since leaf pfC81I
    // (question 603 (a)).
    "a text hole's format the interpreter does not draw",
    "a dialog choice other than a list literal (a named list of texts, an array rule)",
    "this `match` pattern",
    "a `let` clause pattern other than a name",
    "a field of this type",
    "this built-in call",
    "this operator row",
    "this equality",
    "this conversion",
    "this expression",
    "this statement",
    "a store of this type",
    "a read of this name",
    "a read of this field",
];

/// The Unsupported stops that are run-time bounds, as a
/// [`ldh_interp::Limit`] is: no failure.
pub const RUN_TIME_BOUNDS: &[&str] = &["`emit`s nested past the run-time bound"];

/// How many ticks an accepted program runs.
pub const TICKS: u32 = 16;

/// What judging one program found.
#[derive(Clone, Debug, Default)]
pub struct Judged {
    pub parsed: bool,
    pub accepted: bool,
    pub typed: bool,
    /// Whether the interpreter ran it for at least one tick.
    pub ran: bool,
    pub failures: Vec<Failure>,
}

fn failure(property: Property, key: String, detail: impl Into<String>) -> Failure {
    Failure {
        property,
        key,
        detail: detail.into(),
    }
}

/// Judges `source`, one file, against every property.
pub fn judge(source: &str) -> Judged {
    let mut j = Judged::default();
    let files = vec![ldh_syntax::check("fuzz.ldh", source)];
    if !files[0].errors().is_empty() {
        return j;
    }
    j.parsed = true;
    let checked = match catch_unwind(AssertUnwindSafe(|| ldh_check::check(&files))) {
        Ok(c) => c,
        Err(p) => {
            j.failures.push(panicked("check", p));
            return j;
        }
    };
    let errors: Vec<Code> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code)
        .collect();
    j.accepted = errors.is_empty();
    j.typed = checked.runnable().is_some();
    let names = || Names::of(source, &checked.program.symbols);
    // Every program's tree, refused or not (part 12 Revision 65).
    for v in crate::typed_ast::violations(&checked.typed, &[source]) {
        j.failures.push(typed_ast_failure(&v));
    }
    match checked.runnable() {
        None if j.accepted => j.failures.push(untyped(&files, &names())),
        Some(typed) if typed.start.is_some() => {
            let (ticks, outcome) = run(&checked);
            j.ran = ticks > 0;
            j.failures.extend(outcome);
        }
        _ => {}
    }
    j
}

/// Property (2) broken: keyed by the rule and the types it names, each
/// standalone number `N` (a declaration's index, a literal's value, an
/// array's length) and a scalar's width (`U16`) kept.
pub fn typed_ast_failure(v: &crate::typed_ast::Violation) -> Failure {
    let mut shape = String::new();
    let mut in_word = false;
    for c in v.what.chars() {
        if c.is_ascii_digit() && !in_word {
            if !shape.ends_with('N') {
                shape.push('N');
            }
            continue;
        }
        in_word = c.is_alphanumeric() || c == '_';
        shape.push(c);
    }
    let key = format!("typed-ast: {}: {shape}", v.rule);
    failure(Property::TypedAst, key, v.at.clone())
}

/// The buttons held at `tick`: each button for two ticks in turn, then two
/// ticks of none, so press and release handlers fire.
fn held(tick: u32) -> Vec<Button> {
    use Button::*;
    const ORDER: [Button; 8] = [A, B, Start, Select, Up, Down, Left, Right];
    ORDER
        .get((tick / 2) as usize % 9)
        .map_or(Vec::new(), |b| vec![*b])
}

/// Runs a typed program: how many ticks it finished, and the failure its
/// end is, if any.
fn run(checked: &ldh_check::Checked<'_>) -> (u32, Option<Failure>) {
    let mut ticks = 0;
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<(), RunError> {
        let mut interp = Interp::new(checked)?;
        for tick in 0..TICKS {
            interp.tick(&held(tick))?;
            ticks += 1;
        }
        Ok(())
    }));
    match outcome {
        Ok(result) => (ticks, run_failure(&result)),
        Err(p) => (ticks, Some(panicked("interp", p))),
    }
}

/// The failure an interpreter run's outcome is, if any.
pub fn run_failure(outcome: &Result<(), RunError>) -> Option<Failure> {
    match outcome {
        Ok(())
        | Err(RunError::Debug { .. } | RunError::TestDebug { .. } | RunError::Limit { .. }) => None,
        Err(RunError::Unsupported(u)) if not_yet_built(u) || RUN_TIME_BOUNDS.contains(&u.what) => {
            None
        }
        Err(RunError::Unsupported(u)) => Some(failure(
            Property::Runs,
            format!("unsupported: {}", u.what),
            u.at.clone(),
        )),
        Err(RunError::BadPoke(p)) => Some(failure(Property::Runs, "bad poke".into(), p.clone())),
        // Only the host's key-script door and a test's statements raise it;
        // the fuzzer drives `Interp::tick` directly.
        Err(e @ RunError::KeysOpposing { .. }) => Some(failure(
            Property::Runs,
            "opposing keys".into(),
            e.to_string(),
        )),
        // The fuzzer starts every run in the program's own start scene.
        Err(RunError::UnknownScene { given, .. }) => Some(failure(
            Property::Runs,
            "unknown scene".into(),
            given.clone(),
        )),
        // Only a test's `sav` raises it; the fuzzer runs no tests.
        Err(e @ RunError::Sav { .. }) => Some(failure(Property::Runs, "sav".into(), e.to_string())),
    }
}

/// Whether `u` is a construct the interpreter does not run yet.
pub fn not_yet_built(u: &Unsupported) -> bool {
    NOT_YET_BUILT.contains(&u.what)
}

fn panicked(phase: &str, payload: Box<dyn std::any::Any + Send>) -> Failure {
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with no message".into());
    let first = message.lines().next().unwrap_or("").to_owned();
    let key = format!("panic in {phase}: {}", digits_out(&first));
    failure(Property::Runs, key, message)
}

/// Property (1)'s first half broken: accepted with no typed AST, keyed by
/// the class of the elaborator's first reason ([`crate::key`]).
fn untyped(files: &[Parse], names: &Names) -> Failure {
    let probe = catch_unwind(AssertUnwindSafe(|| elaborated(files)));
    let Ok(probe) = probe else {
        return failure(Property::Runs, "untyped: the probe panicked".into(), "");
    };
    // An error first: a warning the elaborator also gave refuses nothing.
    let first = probe
        .diags
        .iter()
        .find(|l| l.starts_with("D-"))
        .or(probe.defects.first())
        .or(probe.earlier.first())
        .or(probe.diags.first());
    let (reason, detail) = match first {
        Some(l) => (line_class(l, names), l.clone()),
        None => ("no reason given".to_owned(), String::new()),
    };
    failure(Property::Runs, format!("untyped: {reason}"), detail)
}
