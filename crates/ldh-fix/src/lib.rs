//! `ldh fix`'s core (08 ▸ `ldh fix`; 07 ▸ Verbs): the edits diagnostics
//! and lints carry, applied to a game's sources in memory.
//!
//! [`fix`] checks the game as `ldh check` does and, when it checks clean,
//! lints it as `ldh lint` does. Each diagnostic's fix (its edits, made
//! together or not at all) is a [`Change`]; with `--all` so is each
//! suggestion, an edit that can change a value (08 ▸ Style guide 5;
//! rulings ▸ Hundred-ninth round 4). `--only` filters both and never
//! promotes a suggestion (rulings ▸ Hundred-twenty-first round 6). The
//! changes are taken in a fixed order, every fix before any suggestion,
//! each kind in the order `ldh check` and then `ldh lint` print their
//! diagnostics; a change one of whose edits overlaps an edit already taken
//! is skipped. The game is then checked again, and a change with which it
//! has more errors of some code in some file than it had without it is
//! skipped too, its file kept as it was.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod apply;
mod diff;
mod text;

use std::collections::HashMap;

use ldh_check::{CheckOptions, SourceFile, TargetError};
use ldh_diag::{Code, Diagnostic, Edit, Severity, Span};
use ldh_lint::LintOptions;
use ldh_target::Target;
use serde::Serialize;

/// What to apply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixOptions {
    /// `--only CODE`, each time given: apply these codes' edits alone.
    /// Empty applies every code's.
    pub only: Vec<Code>,
    /// `--all`: apply suggestions as well as fixes.
    pub all: bool,
    /// `--target T`, checked as `ldh check` checks it.
    pub target: Option<Target>,
}

/// Which of a diagnostic's edit lists a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A fix: an edit that changes no value, applied by default.
    Fix,
    /// A suggestion: an edit that can change a value, applied with `--all`.
    Suggestion,
}

/// One diagnostic's fix or suggestion: its edits, made together or not at
/// all (D-TASK-NEVER-WAITS rewrites `task` and deletes each `await`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub code: Code,
    pub kind: Kind,
    pub edits: Vec<Edit>,
}

/// Why a change was not made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Skip {
    /// An edit overlaps one of an earlier change's, `code`'s at `at`.
    Overlaps { code: Code, at: Span },
    /// Checked again with it, the game had more errors of these codes.
    WouldIntroduce(Vec<Code>),
    /// Checked again with it, the game's target would not settle: the
    /// manifest no longer declares the `--target` given.
    TargetUnsettled,
    /// A file does not hold the text an edit replaces where it says, which
    /// is a defect in the check that made it.
    Mismatch,
}

/// A change not made, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    #[serde(flatten)]
    pub change: Change,
    pub why: Skip,
}

/// One source, before and after the fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedFile {
    pub name: String,
    pub before: String,
    pub after: String,
}

/// What [`fix`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixReport {
    /// The target the game was checked for.
    pub target: Target,
    /// Every source, in the order given.
    pub files: Vec<FixedFile>,
    /// The changes made, in the order they were taken.
    pub applied: Vec<Change>,
    /// The changes not made, in the order they were taken.
    pub skipped: Vec<Skipped>,
    /// Without `--all`, the suggestions `--only` admits, which were left.
    pub suggestions_left: usize,
}

impl FixReport {
    /// The files the fixes change, in order.
    pub fn changed(&self) -> impl Iterator<Item = &FixedFile> {
        self.files.iter().filter(|f| f.before != f.after)
    }

    /// One line per edit, made or skipped, then without `--all` the count
    /// of suggestions left (08 ▸ `ldh fix`).
    pub fn text(&self) -> String {
        text::report(self)
    }

    /// A unified diff of each changed file (`--dry-run`).
    pub fn diff(&self) -> String {
        let applied: Vec<&Change> = self.applied.iter().collect();
        self.changed()
            .map(|f| diff::unified(&f.name, &f.before, &apply::edits_in(&f.name, &applied)))
            .collect()
    }
}

/// Applies the fixes of `sources`' diagnostics and lints, and with
/// `options.all` their suggestions, as the crate's doc says.
pub fn fix(sources: &[SourceFile], options: &FixOptions) -> Result<FixReport, TargetError> {
    let check_options = CheckOptions {
        target: options.target,
        deny_warnings: false,
    };
    let checked = ldh_interp::check_game(sources, &check_options)?;
    let target = checked.target;
    let baseline = error_counts(&checked.diagnostics);
    let diagnostics = with_lints(sources, checked, options)?;

    let admitted = |d: &&Diagnostic| options.only.is_empty() || options.only.contains(&d.code);
    let fixes = unique(changes(diagnostics.iter().filter(admitted), Kind::Fix));
    let suggestions = unique(changes(
        diagnostics.iter().filter(admitted),
        Kind::Suggestion,
    ));
    let suggestions_left = if options.all { 0 } else { suggestions.len() };
    let mut candidates = fixes;
    if options.all {
        candidates.extend(suggestions);
    }
    candidates = unique(candidates);

    let mut skipped = Vec::new();
    let mut taken: Vec<Change> = Vec::new();
    for change in candidates {
        if !apply::fits(&change, sources) {
            skipped.push(Skipped {
                change,
                why: Skip::Mismatch,
            });
        } else if let Some(why) = overlap(&change, &taken) {
            skipped.push(Skipped { change, why });
        } else {
            taken.push(change);
        }
    }

    let applied = recheck(sources, &check_options, &baseline, taken, &mut skipped);
    let refs: Vec<&Change> = applied.iter().collect();
    let files = sources
        .iter()
        .map(|s| FixedFile {
            name: s.name.clone(),
            before: s.text.clone(),
            after: apply::apply(&s.text, &apply::edits_in(&s.name, &refs)),
        })
        .collect();
    Ok(FixReport {
        target,
        files,
        applied,
        skipped,
        suggestions_left,
    })
}

/// The check's diagnostics and, when it found no error, the lints in place
/// of the checker's own (which `ldh lint` reports with the rest), as `ldh
/// lint` selects them: an opt-in lint only when `--only` names it.
fn with_lints(
    sources: &[SourceFile],
    checked: ldh_check::SourcesReport,
    options: &FixOptions,
) -> Result<Vec<Diagnostic>, TargetError> {
    if checked.has_errors() {
        return Ok(checked.diagnostics);
    }
    let lint_options = LintOptions {
        only: options
            .only
            .iter()
            .copied()
            .filter(|c| ldh_lint::is_lint(*c))
            .collect(),
        deny: Vec::new(),
    };
    let lints = ldh_lint::lint_sources(sources, options.target, &lint_options)?;
    let mut out: Vec<Diagnostic> = checked
        .diagnostics
        .into_iter()
        .filter(|d| d.severity != Severity::Lint)
        .collect();
    out.extend(lints.diagnostics);
    Ok(out)
}

/// Each diagnostic's edits of `kind` as a change, in order.
fn changes<'a>(diagnostics: impl Iterator<Item = &'a Diagnostic>, kind: Kind) -> Vec<Change> {
    diagnostics
        .filter_map(|d| {
            let edits = match kind {
                Kind::Fix => &d.fixes,
                Kind::Suggestion => &d.suggestions,
            };
            (!edits.is_empty()).then(|| Change {
                code: d.code,
                kind,
                edits: edits.clone(),
            })
        })
        .collect()
}

/// `changes` with each later change whose edits an earlier one's equal
/// dropped: two diagnostics asking for one edit (two assignments to one
/// `let`) make it once.
fn unique(changes: Vec<Change>) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    for c in changes {
        if !out.iter().any(|o| o.edits == c.edits) {
            out.push(c);
        }
    }
    out
}

/// Why `change` cannot join `taken`: the first taken edit one of its edits
/// conflicts with.
fn overlap(change: &Change, taken: &[Change]) -> Option<Skip> {
    for t in taken {
        for f in &t.edits {
            if change.edits.iter().any(|e| apply::conflict(e, f)) {
                return Some(Skip::Overlaps {
                    code: t.code,
                    at: f.span.clone(),
                });
            }
        }
    }
    None
}

/// The errors of each code in each file.
type ErrorCounts = HashMap<(String, Code), usize>;

fn error_counts(diagnostics: &[Diagnostic]) -> ErrorCounts {
    let mut counts = ErrorCounts::new();
    for d in diagnostics.iter().filter(|d| d.severity == Severity::Error) {
        *counts.entry((d.primary.file.clone(), d.code)).or_default() += 1;
    }
    counts
}

/// The codes with more errors in some file in `after` than in `before`,
/// in code order. Errors are counted, not placed, since an edit moves
/// every span after it.
fn introduced(before: &ErrorCounts, after: &ErrorCounts) -> Vec<Code> {
    let mut codes: Vec<Code> = after
        .iter()
        .filter(|(k, n)| **n > before.get(*k).copied().unwrap_or(0))
        .map(|((_, code), _)| *code)
        .collect();
    codes.sort();
    codes.dedup();
    codes
}

/// The errors of `sources` checked again, or `None` when the target no
/// longer settles.
fn errors_of(sources: &[SourceFile], options: &CheckOptions) -> Option<ErrorCounts> {
    let report = ldh_interp::check_game(sources, options).ok()?;
    Some(error_counts(&report.diagnostics))
}

/// The changes of `taken` the game, checked again, keeps without a new
/// error; the rest go to `skipped`. All of them together are tried first,
/// in one check; only when that adds an error is each tried in turn, on
/// the ones kept before it.
fn recheck(
    sources: &[SourceFile],
    options: &CheckOptions,
    baseline: &ErrorCounts,
    taken: Vec<Change>,
    skipped: &mut Vec<Skipped>,
) -> Vec<Change> {
    if taken.is_empty() {
        return taken;
    }
    let every: Vec<&Change> = taken.iter().collect();
    if let Some(after) = errors_of(&apply::apply_all(sources, &every), options)
        && introduced(baseline, &after).is_empty()
    {
        return taken;
    }
    let mut kept: Vec<Change> = Vec::new();
    let mut current = baseline.clone();
    for change in taken {
        let mut trial: Vec<&Change> = kept.iter().collect();
        trial.push(&change);
        let why = match errors_of(&apply::apply_all(sources, &trial), options) {
            None => Some(Skip::TargetUnsettled),
            Some(after) => {
                let new = introduced(&current, &after);
                if new.is_empty() {
                    current = after;
                    None
                } else {
                    Some(Skip::WouldIntroduce(new))
                }
            }
        };
        match why {
            None => kept.push(change),
            Some(why) => skipped.push(Skipped { change, why }),
        }
    }
    kept
}
