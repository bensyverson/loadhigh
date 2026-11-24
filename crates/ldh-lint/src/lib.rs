//! The lint catalog over the typed AST (08 ▸ Lint catalog; 07 ▸ Verbs:
//! `ldh lint [PATH] [--only CODE] [--deny CODE]`).
//!
//! [`lint_sources`] runs every lint over a game `ldh check` accepted: the
//! ones the checker emits itself (L-SHADOWS-FRAME, L-SFX-VOICE-OWNED) and
//! this crate's, which read the accepted typed AST and the source text.
//! It checks first, as `ldh check` does, and a refused game reports its
//! errors instead, since a lint judges a program that compiles. Which
//! lints are reported (`--only`) and which count as errors (`--deny`) is
//! decided here too, so the executable only prints.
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

mod counter_wrap;
mod ctx;
mod divide_in_loop;
mod every_await;
mod handler_waits;
mod hardcoded_map;
mod hit_edge;
mod kill_after_await;
mod long_file;
mod none_test;
mod owned;
mod save_without_has;
mod shared_cursor;
mod spawn_order;
mod text_on_bg;
mod units;
mod unused;
mod var_never_mutated;
mod var_reset;
mod wait_in_loop;
mod wait_spin;
mod walk;
mod word_wider;

use ldh_check::{CheckOptions, SourceFile, TargetError};
use ldh_diag::{Code, Diagnostic, Severity};
use ldh_ir::ast::Program;
use ldh_syntax::Parse;
use ldh_target::Target;

pub use ctx::Ctx;

/// Which lints to report, and which to count as errors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintOptions {
    /// `--only CODE`, each time given: report these lints alone, an
    /// [`OPT_IN`] lint among them. Empty reports every lint but the
    /// opt-in ones.
    pub only: Vec<Code>,
    /// `--deny CODE`, each time given: these lints print and count as
    /// `error[L-…]` (08 ▸ Style guide 8).
    pub deny: Vec<Code>,
}

/// What linting a game found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintReport {
    /// The target the game was checked for.
    pub target: Target,
    /// The lints, in file order, then source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl LintReport {
    /// Whether `ldh lint` found anything, which makes it exit 1 (07 ▸
    /// Verbs: an assertion verb returns 1 on a finding).
    pub fn has_findings(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

/// The lints that report only when `--only` names them: ones whose
/// finding is a choice, not a mistake (08 ▸ Lint catalog; rulings ▸
/// Hundred-twenty-third round 4).
pub const OPT_IN: &[Code] = &[Code::EveryAwaitCadence];

/// Whether `code` is a lint, one `--only` and `--deny` may name.
pub fn is_lint(code: Code) -> bool {
    code.severity() == Severity::Lint
}

/// Checks `sources` as `ldh check` does (`ldh_interp::check_game`, which
/// also computes the constants, so D-LET-FAULTS counts) and, when it
/// accepts the game, lints it; a refused game reports its errors alone.
pub fn lint_sources(
    sources: &[SourceFile],
    target: Option<Target>,
    options: &LintOptions,
) -> Result<LintReport, TargetError> {
    let checked = ldh_interp::check_game(
        sources,
        &CheckOptions {
            target,
            deny_warnings: false,
        },
    )?;
    if checked.has_errors() {
        return Ok(LintReport {
            target: checked.target,
            diagnostics: checked
                .diagnostics
                .into_iter()
                .filter(|d| d.severity == Severity::Error)
                .collect(),
        });
    }
    let game = ldh_check::parse_game(
        sources,
        &CheckOptions {
            target,
            deny_warnings: false,
        },
    )?;
    let check = game.check();
    let mut diagnostics = match check.checked.as_ref().and_then(|c| c.runnable()) {
        Some(typed) if !check.report.has_errors() => {
            let mut ds: Vec<Diagnostic> = check
                .report
                .diagnostics
                .iter()
                .filter(|d| d.severity == Severity::Lint)
                .cloned()
                .collect();
            ds.extend(lint(&game.parses, typed));
            select(ds, options)
        }
        _ => Vec::new(),
    };
    diagnostics.sort_by(|a, b| {
        (&a.primary.file, a.primary.start).cmp(&(&b.primary.file, b.primary.start))
    });
    Ok(LintReport {
        target: check.report.target,
        diagnostics,
    })
}

/// This crate's lints over an accepted program: `parses` are the program's
/// own files, in the order the typed AST's file ids number them.
pub fn lint(parses: &[Parse], typed: &Program) -> Vec<Diagnostic> {
    let cx = Ctx::new(parses, typed);
    let mut out = Vec::new();
    out.extend(var_never_mutated::check(&cx));
    out.extend(unused::check(&cx));
    out.extend(long_file::check(&cx));
    out.extend(hardcoded_map::check(&cx));
    out.extend(text_on_bg::check(&cx));
    out.extend(save_without_has::check(&cx));
    out.extend(shared_cursor::check(&cx));
    out.extend(divide_in_loop::check(&cx));
    out.extend(none_test::check(&cx));
    out.extend(word_wider::check(&cx));
    out.extend(handler_waits::check(&cx));
    out.extend(kill_after_await::check(&cx));
    out.extend(hit_edge::check(&cx));
    out.extend(counter_wrap::check(&cx));
    out.extend(every_await::check(&cx));
    out.extend(var_reset::check(&cx));
    out.extend(wait_in_loop::check(&cx));
    out.extend(spawn_order::check(&cx));
    out.extend(wait_spin::check(&cx));
    out
}

/// `--only` and `--deny` applied; an [`OPT_IN`] lint is reported only
/// when `--only` names it.
fn select(diagnostics: Vec<Diagnostic>, options: &LintOptions) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter(|d| {
            if options.only.is_empty() {
                !OPT_IN.contains(&d.code)
            } else {
                options.only.contains(&d.code)
            }
        })
        .map(|mut d| {
            if options.deny.contains(&d.code) {
                d.severity = Severity::Error;
            }
            d
        })
        .collect()
}
