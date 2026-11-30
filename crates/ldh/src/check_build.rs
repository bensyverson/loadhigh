//! `ldh check`'s word of what `ldh build` will refuse (07 ▸ Verbs ▸ `ldh
//! check`): a game with no error is lowered as `ldh build` first lowers it,
//! with no art and no gbcli, and a refusal is W-BUILD-REFUSES. What only
//! the art, the emitter or the link would refuse is still the build's alone.

use ldh_check::{Checked, SourceFile, SourcesReport};
use ldh_diag::{Code, Diagnostic, Severity, Span};
use ldh_lower::LowerError;

use crate::check_fonts::finish;
use crate::error::CliError;
use crate::game::Game;

/// Adds the build's refusal of the game at `path` to `report`, when
/// `report` holds no error of its own (a warning `--deny-warnings` promoted
/// is none), promoted to an error under `deny_warnings`.
pub fn add_build_refusal(
    path: &str,
    sources: &[SourceFile],
    game: &Game,
    checked: Option<&Checked<'_>>,
    deny_warnings: bool,
    report: &mut SourcesReport,
) -> Result<(), CliError> {
    let errors = report
        .diagnostics
        .iter()
        .any(|d| d.code.severity() == Severity::Error);
    let Some(checked) = checked.filter(|_| !errors) else {
        return Ok(());
    };
    let Err(refusal) = ldh_lower::lower(checked) else {
        return Ok(());
    };
    let Some(mut d) = diagnostic(path, sources, game, checked, refusal) else {
        return Ok(());
    };
    if deny_warnings {
        d.severity = Severity::Error;
    }
    finish(sources, report, vec![d])
}

/// The warning for `refusal`: a construct the backend has yet to lower says
/// so, and anything else is the build's own message and remedy.
fn diagnostic(
    path: &str,
    sources: &[SourceFile],
    game: &Game,
    checked: &Checked<'_>,
    refusal: LowerError,
) -> Option<Diagnostic> {
    let (at, what) = match &refusal {
        // The checker's verdict, already reported.
        LowerError::NotRunnable => return None,
        LowerError::Unsupported { what, at } => (at.clone(), Some(what.clone())),
        LowerError::Unbuilt { at, .. } => (at.clone(), None),
        LowerError::Overrun(o) => (o.at.clone(), None),
        LowerError::Limit { .. } | LowerError::Internal(_) => (String::new(), None),
    };
    let span = line_span(sources, game, &at).or_else(|| manifest_span(game, checked))?;
    let d = match what {
        Some(what) => Diagnostic::from_catalog(Code::BuildRefuses, span, &[("what", &what)]),
        None => {
            let build = crate::ir::lower_error(path, refusal);
            Diagnostic::from_catalog_also(Code::BuildRefuses, span, &[("why", &build.message)])
                .map(|d| d.with_remedy(build.remedy))
        }
    };
    Some(d.expect("08's template, filled with its holes"))
}

/// The line a lowering's `at` names, from its first non-blank character:
/// `file:line`, or `file:line (called from file:line)`, of which the first
/// that is one of the game's own files is taken, since a std module's line
/// has no file to open.
pub fn line_span(sources: &[SourceFile], game: &Game, at: &str) -> Option<Span> {
    at.trim_end_matches(')')
        .split(" (called from ")
        .find_map(|place| {
            let (file, line) = place.rsplit_once(':')?;
            let i = sources.iter().position(|s| s.name == file)?;
            let n: usize = line.parse().ok()?;
            let text = &sources[i].text;
            let before: usize = text
                .split_inclusive('\n')
                .take(n.checked_sub(1)?)
                .map(str::len)
                .sum();
            let line = text[before..].lines().next()?;
            let start = before + line.len() - line.trim_start().len();
            let end = before + line.trim_end().len();
            Some(game.parses.get(i)?.span(start, end.max(start)))
        })
}

/// Where a refusal that names no line stands: the game's manifest, or the
/// first file's start where it has none.
fn manifest_span(game: &Game, checked: &Checked<'_>) -> Option<Span> {
    let declared = checked.typed.game.as_ref().and_then(|g| {
        let parse = game.parses.get(g.origin.file.0 as usize)?;
        Some(parse.span(g.origin.span.start as usize, g.origin.span.end as usize))
    });
    declared.or_else(|| Some(game.parses.first()?.span(0, 0)))
}
