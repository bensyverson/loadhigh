//! `ldh check`'s evaluation of the constants (rulings ▸ Fifty-first round
//! 1, question 351): a top-level constant that cannot be computed is a
//! compile error, D-LET-FAULTS at its name, whether or not any path reads
//! it, as the ROM folds every constant at build time. ldh-check holds no
//! evaluator, so the pass is this crate's: the evaluation a run makes
//! before tick 0 (consts.rs ▸ every_constant), each fault in the words a
//! run's stop gives it.

use ldh_check::Checked;
use ldh_diag::{Code, Diagnostic, Span};
use ldh_ir::ast::{GlobalId, Link};

use ldh_tables::RandStream;

use crate::error::{Fault, Limit};
use crate::exec::STEPS_PER_TICK;
use crate::model::Model;
use crate::{blank_world, consts, depth, report};

/// The constants of `checked`, a program the checker accepted, that cannot
/// be computed: one D-LET-FAULTS per cause, in declaration order, each
/// under the step budget a tick gets. They are evaluated apart from the
/// run's setup (model.rs ▸ Model::for_constants), so a program a run
/// cannot start (no `start`, a construct it does not run) has its
/// constants checked too; a refused program gives none, since the checker
/// says why, and so does one whose types nest past the interpreter's
/// stack (depth.rs ▸ check_nesting), its own gap.
pub fn constant_faults(checked: &Checked<'_>) -> Vec<Diagnostic> {
    constant_faults_within(checked, STEPS_PER_TICK)
}

/// [`constant_faults`] with each constant's evaluation held to
/// `step_budget` steps (`--step-budget`).
pub fn constant_faults_within(checked: &Checked<'_>, step_budget: u32) -> Vec<Diagnostic> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    if depth::check_nesting(typed).is_err() {
        return Vec::new();
    }
    let model = Model::for_constants(&checked.program, typed);
    // A stream for each `rng`, which no constant reads: never a guess.
    let rng = vec![RandStream::DEFAULT; 1 + typed.rngs.len()];
    let mut world = blank_world(&model, model.start, rng, step_budget);
    consts::every_constant(&model, &mut world)
        .into_iter()
        .filter(|(_, f)| !consts::is_gap(f))
        .filter_map(|(g, f)| at_name(checked, g, &f))
        .collect()
}

/// D-LET-FAULTS for constant `g`'s fault `f`, at its name; none for a
/// constant the language implies or a std module's, which has no file of
/// the program's to point into.
fn at_name(checked: &Checked<'_>, g: GlobalId, f: &Fault) -> Option<Diagnostic> {
    let decl = checked.typed.globals.get(g.index())?;
    let o = &decl.origin;
    if !matches!(o.link, Link::Cst(_)) {
        return None;
    }
    let file = checked.program.files.get(o.file.0 as usize)?;
    let source = file.source();
    let (start, end) = name_range(source, o.span.start as usize, &decl.name);
    let before = &source[..start];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let span = Span {
        file: file.file_name().to_owned(),
        start,
        end,
        line: before.matches('\n').count() as u32 + 1,
        col: source[line_start..start].chars().count() as u32 + 1,
    };
    Diagnostic::from_catalog(
        Code::LetFaults,
        span,
        &[("name", &decl.name), ("fault", &fault_text(f))],
    )
    .ok()
}

/// The bytes of `name` in the declaration starting at `start` (`let B: u8
/// = …`), or the declaration's first byte's when it is not found there.
fn name_range(source: &str, start: usize, name: &str) -> (usize, usize) {
    let decl = source.get(start..).unwrap_or("");
    let after_let = decl
        .strip_prefix("let")
        .map_or(0, |rest| 3 + rest.len() - rest.trim_start().len());
    if decl[after_let..].starts_with(name) {
        (start + after_let, start + after_let + name.len())
    } else {
        (start, start)
    }
}

/// The fault in the words a run's stop gives it, without the tick: a
/// constant is computed before any.
fn fault_text(f: &Fault) -> String {
    match f {
        Fault::Check(c) => c.to_string(),
        Fault::Limit(Limit::StepBudget, at) => {
            report::with_at("its evaluation ran past the step budget", at)
        }
        Fault::Limit(limit, at) => report::with_at(limit.what(), at),
        // The interpreter's gap (consts.rs ▸ is_gap), never reported.
        f => f.clone().at_tick(0).to_string(),
    }
}
