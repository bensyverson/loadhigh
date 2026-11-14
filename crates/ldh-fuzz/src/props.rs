//! The properties one program is judged by.
//!
//! What each reads, and how it keeps clear of programs that are refused or
//! not runnable yet on purpose:
//!
//! - (1) Runs: only a program today's checker accepts (no error). Its
//!   `Checked::typed` must be Some; then ldh-interp runs it for [`TICKS`]
//!   ticks of a fixed input, unless it has no `start` (a module). A debug
//!   check or a [`ldh_interp::Limit`] is the program's or a documented
//!   bound, and an Unsupported naming a construct of [`NOT_YET_BUILT`] or
//!   [`RUN_TIME_BOUNDS`] is documented as not built; any other Unsupported
//!   and any panic, in the checker or the interpreter, is a failure.
//! - (2) TypedAst: the typed AST of an accepted program ([`crate::typed_ast`]).
//! - (3) Agree: a program today's checker refuses with nothing but codes
//!   shadow mode takes from the elaborator, which the elaborator refuses
//!   with nothing else either (no defect, no desugarer or resolver error):
//!   both must give the same set of those codes. A program either checker
//!   refuses for another reason is out of reach of the comparison, as it is
//!   of shadow mode. An accepted program the elaborator refuses is (1)'s
//!   "no typed AST", which shadow mode cannot see.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ldh_check::core_lang::debug::{elaborated, from_elaborator};
use ldh_diag::{Code, Diagnostic, Severity};
use ldh_interp::{Interp, OPTIONAL_CHAIN, RunError, Unsupported};
use ldh_ir::Button;
use ldh_syntax::Parse;

use crate::key::{Names, digits_out, line_class, message_class};

/// Which property a failure breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Property {
    /// (1) An accepted program has a typed AST and runs.
    Runs,
    /// (2) The typed AST keeps part 12's guarantees.
    TypedAst,
    /// (3) Today's checker and the elaborator agree.
    Agree,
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
/// run yet, each documented as not built (stage C, part 2, "not run yet",
/// "not built yet", "does not run yet", "cannot … yet"), so a stop on one
/// is no failure. Every other Unsupported is, ldh-interp's defect stop
/// ([`ldh_interp::MISTYPED`]) among them. An approximation: the general
/// "… does not run yet" / "… cannot … yet" stops are ldh-interp's arms for
/// the variants it does not run, which a dispatch bug that sends a variant
/// to the wrong arm would reach too; those arms list their variants, and a
/// variant dispatched elsewhere stops as MISTYPED (leaf kiPEIG).
pub const NOT_YET_BUILT: &[&str] = &[
    OPTIONAL_CHAIN,
    "a task call (stage C)",
    "an `await` (stage C)",
    "a scene setting (part 2)",
    "a recycling spawn that replaces its own spawner",
    "`suspend K` past 64 walk groups",
    "an item the interpreter does not run yet",
    "a ring method (not run yet)",
    "a built-in with an inout argument (not run yet)",
    "a call statement of a ring (not run yet)",
    "a built-in called as a statement (not run yet)",
    "an `await` of a built-in wait (not run yet)",
    "a `match` pattern the interpreter does not run yet",
    "a `let` clause pattern other than a name (not run yet)",
    "`none` of a type that is no reference (not run yet)",
    "a field of this type (not built yet)",
    "a built-in call the interpreter does not run yet",
    "an operator row the interpreter does not run yet",
    "an equality the interpreter does not run yet",
    "a conversion the interpreter does not run yet",
    "an expression the interpreter does not run yet",
    "a statement the interpreter does not run yet",
    "a type the interpreter cannot store yet",
    "a name the interpreter cannot read yet",
    "a field the interpreter cannot read yet",
    "a `for` over a protocol or a table (not built yet)",
    "a `for` pattern other than a name",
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
    j.typed = checked.typed.is_some();
    let names = || Names::of(source, &checked.program.symbols);
    match &checked.typed {
        None if j.accepted => j.failures.push(untyped(&files, &names())),
        None => j
            .failures
            .extend(disagreement(&files, &checked.diagnostics, &names())),
        Some(typed) => {
            for v in crate::typed_ast::violations(typed, &[source]) {
                j.failures.push(typed_ast_failure(&v));
            }
            if typed.start.is_some() {
                let (ticks, outcome) = run(&checked);
                j.ran = ticks > 0;
                j.failures.extend(outcome);
            }
        }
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
        Ok(()) | Err(RunError::Debug { .. } | RunError::Limit { .. }) => None,
        Err(RunError::Unsupported(u)) if not_yet_built(u) || RUN_TIME_BOUNDS.contains(&u.what) => {
            None
        }
        Err(RunError::Unsupported(u)) => Some(failure(
            Property::Runs,
            format!("unsupported: {}", u.what),
            u.at.clone(),
        )),
        Err(RunError::BadPoke(p)) => Some(failure(Property::Runs, "bad poke".into(), p.clone())),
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

/// Whether shadow mode compares `code`: an error's code it takes from the
/// elaborator.
fn compared(code: Code) -> bool {
    from_elaborator(code) && code.name().starts_with("D-")
}

/// Property (3) on a refused program, when it is in the comparison's
/// reach: keyed by each code only one checker gives, as the class of each of that
/// checker's diagnostics of it ([`disagreement_of`]).
fn disagreement(files: &[Parse], diags: &[Diagnostic], names: &Names) -> Option<Failure> {
    let today: Vec<&Diagnostic> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    if !today.iter().all(|d| compared(d.code)) {
        return None;
    }
    let probe = catch_unwind(AssertUnwindSafe(|| elaborated(files))).ok()?;
    if !probe.defects.is_empty() || !probe.earlier.is_empty() {
        return None;
    }
    let mut f = disagreement_of(diags, &probe.diags, names)?;
    f.detail = probe.diags.join("\n");
    Some(f)
}

/// Property (3) on today's diagnostics `diags` and the elaborator's
/// lines (`CODE [subject] message | remedy`): None when either holds a
/// code the comparison does not take, or when both give the same set;
/// else keyed by each code only one checker gives, as the class of each of that
/// checker's diagnostics of it, each class once, sorted.
pub fn disagreement_of(diags: &[Diagnostic], lines: &[String], names: &Names) -> Option<Failure> {
    let today: Vec<&Diagnostic> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    if !today.iter().all(|d| compared(d.code)) {
        return None;
    }
    let mut elab = Vec::new();
    for line in lines {
        let code = line.split(' ').next().and_then(Code::from_name)?;
        if code.name().starts_with("D-") {
            if !compared(code) {
                return None;
            }
            elab.push((code, line));
        }
    }
    let today_codes: Vec<Code> = today.iter().map(|d| d.code).collect();
    let elab_codes: Vec<Code> = elab.iter().map(|(c, _)| *c).collect();
    let (today_only, elab_only) = differences(&today_codes, &elab_codes)?;
    // Every class of each one-sided code, sorted and once each, so a new
    // class behind a known one of the same code is a new key.
    let today_classes: BTreeSet<String> = today
        .iter()
        .filter(|d| today_only.contains(&d.code.name()))
        .map(|d| message_class(d.code, &d.message, names))
        .collect();
    let elab_classes: BTreeSet<String> = elab
        .iter()
        .filter(|(c, _)| elab_only.contains(&c.name()))
        .map(|(_, l)| line_class(l, names))
        .collect();
    let key = agree_key(
        &today_classes.into_iter().collect::<Vec<_>>(),
        &elab_classes.into_iter().collect::<Vec<_>>(),
    );
    Some(failure(Property::Agree, key, ""))
}

/// The codes shadow mode compares that only today's checker gives, and
/// those only the elaborator gives, sorted; None when there are none.
type Differences = (Vec<&'static str>, Vec<&'static str>);

fn differences(today: &[Code], elaborator: &[Code]) -> Option<Differences> {
    let set = |cs: &[Code]| -> BTreeSet<&'static str> {
        cs.iter()
            .filter(|c| compared(**c))
            .map(|c| c.name())
            .collect()
    };
    let (t, e) = (set(today), set(elaborator));
    if t == e {
        return None;
    }
    let today_only = t.difference(&e).copied().collect();
    let elab_only = e.difference(&t).copied().collect();
    Some((today_only, elab_only))
}

/// `agree: only today A; only the elaborator B`, each side's items
/// joined by ` + `.
fn agree_key<S: AsRef<str>>(today_only: &[S], elab_only: &[S]) -> String {
    let join = |xs: &[S], sep: &str| xs.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(sep);
    let mut parts = Vec::new();
    if !today_only.is_empty() {
        parts.push(format!("only today {}", join(today_only, " + ")));
    }
    if !elab_only.is_empty() {
        parts.push(format!("only the elaborator {}", join(elab_only, " + ")));
    }
    format!("agree: {}", parts.join("; "))
}

/// Property (3)'s comparison by codes alone: the codes shadow mode takes
/// from the elaborator, among today's errors and among the elaborator's,
/// as sets, keyed by the codes each side alone gives.
pub fn agree_failure(today: &[Code], elaborator: &[Code]) -> Option<Failure> {
    let (t, e) = differences(today, elaborator)?;
    let one = |xs: Vec<&str>| {
        if xs.is_empty() {
            Vec::new()
        } else {
            vec![xs.join(" ")]
        }
    };
    let key = agree_key(&one(t), &one(e));
    Some(failure(Property::Agree, key, ""))
}
