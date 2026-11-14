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
use ldh_diag::{Code, Severity};
use ldh_interp::{Interp, OPTIONAL_CHAIN, RunError, Unsupported};
use ldh_ir::Button;
use ldh_syntax::Parse;

use crate::tokens::{TYPES, Toks};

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
    /// What groups failures as one defect: the property and its reason with
    /// the program's own names left out.
    pub key: String,
    /// The particulars of this one.
    pub detail: String,
}

/// The constructs ldh-interp names when it stops on something it does not
/// run yet, each documented as not built (stage C, part 2, "not run yet",
/// "not built yet", "does not run yet", "cannot … yet"), so a stop on one
/// is no failure. Every other Unsupported is. `a `for` over this` covers
/// both a protocol's or table's `for` (not built) and a pool `for` over a
/// value that is no pool (a defect): ldh-interp names both alike.
pub const NOT_YET_BUILT: &[&str] = &[
    OPTIONAL_CHAIN,
    "a task call (stage C)",
    "an `await` (stage C)",
    "`suspend` of named kinds (stage C)",
    "a hitbox (part 2)",
    "a scene setting (part 2)",
    "a recycling pool",
    "an item the interpreter does not run yet",
    "a ring method (not run yet)",
    "a built-in with an inout argument (not run yet)",
    "a call statement of a built-in or a ring (not run yet)",
    "a `let` clause pattern other than a name (not run yet)",
    "`none` of a type that is no reference (not run yet)",
    "a field of a record (not built yet)",
    "a built-in call the interpreter does not run yet",
    "an operator row the interpreter does not run yet",
    "an equality the interpreter does not run yet",
    "a conversion the interpreter does not run yet",
    "an expression the interpreter does not run yet",
    "a statement the interpreter does not run yet",
    "a type the interpreter cannot store yet",
    "a name the interpreter cannot read yet",
    "a field the interpreter cannot read yet",
    "a `for` over this",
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
    match &checked.typed {
        None if j.accepted => j.failures.push(untyped(&files, source)),
        None => j.failures.extend(disagreement(&files, &errors)),
        Some(typed) => {
            for v in crate::typed_ast::violations(typed, &[source]) {
                let key = format!("typed-ast: {}", v.rule);
                j.failures.push(failure(Property::TypedAst, key, v.at));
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

fn digits_out(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !out.ends_with('N') {
                out.push('N');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `text` with the program's own names (and numbers) left out, so one
/// defect met in two programs has one key.
fn names_out(text: &str, source: &str) -> String {
    let toks = Toks::new(source);
    let own: BTreeSet<&str> = toks
        .all
        .iter()
        .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
        .filter(|t| !ldh_syntax::is_reserved(t.text) && !TYPES.contains(&t.text))
        .map(|t| t.text)
        .collect();
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if own.contains(word.as_str()) {
            out.push('_');
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    digits_out(&out)
}

/// Property (1)'s first half broken: accepted with no typed AST, keyed by
/// the elaborator's first reason.
fn untyped(files: &[Parse], source: &str) -> Failure {
    let probe = catch_unwind(AssertUnwindSafe(|| elaborated(files)));
    let Ok(probe) = probe else {
        return failure(Property::Runs, "untyped: the probe panicked".into(), "");
    };
    let strip = |l: &str| match l.find("] ") {
        Some(i) if l.contains(" [") || l.starts_with('[') => {
            let code = l.split(' ').next().filter(|c| !c.starts_with('['));
            format!("{} {}", code.unwrap_or(""), &l[i + 2..])
                .trim()
                .to_owned()
        }
        _ => l.to_owned(),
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
        Some(l) => (class(&names_out(&strip(l), source)), l.clone()),
        None => ("no reason given".to_owned(), String::new()),
    };
    failure(Property::Runs, format!("untyped: {reason}"), detail)
}

/// A reason's class: a diagnostic's code, the type it expected and the
/// kind of position (`D-TYPE-MISMATCH expected px in component`), or a
/// defect's words before its particulars (`a cast with no conversion`).
fn class(reason: &str) -> String {
    let word = |s: &str| s.split([' ', ',']).next().unwrap_or("").to_owned();
    let message = reason.split(" | ").next().unwrap_or(reason);
    let Some((code, rest)) = message
        .split_once(' ')
        .filter(|(c, _)| c.starts_with("D-") || c.starts_with("W-"))
    else {
        return message
            .split(':')
            .next()
            .unwrap_or(message)
            .trim()
            .to_owned();
    };
    if let Some((_, e)) = rest.split_once("expected ")
        && let Some((ty, after)) = e.split_once(" in ")
    {
        return format!("{code} expected {ty} in {}", word(after));
    }
    if let Some((_, after)) = rest.split_once(") to ") {
        let mut w = after.split(' ');
        let (ty, pos) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        return format!("{code} to {ty} {pos}");
    }
    match rest.rsplit_once(" in ") {
        Some((_, after)) => format!("{code} in {}", word(after)),
        None => code.to_owned(),
    }
}

/// Whether shadow mode compares `code`: an error's code it takes from the
/// elaborator.
fn compared(code: Code) -> bool {
    from_elaborator(code) && code.name().starts_with("D-")
}

/// Property (3) on a refused program, when it is in the comparison's reach.
fn disagreement(files: &[Parse], today: &[Code]) -> Option<Failure> {
    if !today.iter().all(|c| compared(*c)) {
        return None;
    }
    let probe = catch_unwind(AssertUnwindSafe(|| elaborated(files))).ok()?;
    if !probe.defects.is_empty() || !probe.earlier.is_empty() {
        return None;
    }
    let mut elab = Vec::new();
    for line in &probe.diags {
        let code = line.split(' ').next().and_then(Code::from_name)?;
        if code.name().starts_with("D-") {
            if !compared(code) {
                return None;
            }
            elab.push(code);
        }
    }
    let mut f = agree_failure(today, &elab)?;
    f.detail = probe.diags.join("\n");
    Some(f)
}

/// Property (3)'s comparison: the codes shadow mode takes from the
/// elaborator, among today's errors and among the elaborator's, as sets.
pub fn agree_failure(today: &[Code], elaborator: &[Code]) -> Option<Failure> {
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
    let only = |a: &BTreeSet<&'static str>, b: &BTreeSet<&'static str>| -> Vec<&'static str> {
        a.difference(b).copied().collect()
    };
    let mut parts = Vec::new();
    let today_only = only(&t, &e);
    if !today_only.is_empty() {
        parts.push(format!("only today {}", today_only.join(" ")));
    }
    let elab_only = only(&e, &t);
    if !elab_only.is_empty() {
        parts.push(format!("only the elaborator {}", elab_only.join(" ")));
    }
    let key = format!("agree: {}", parts.join("; "));
    Some(failure(Property::Agree, key, ""))
}
