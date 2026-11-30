//! `ldh check`'s whole answer (07 ▸ Verbs ▸ `ldh check`): the sources
//! parsed and checked once, then, when the checker found no error of its
//! own, every top-level constant computed (rulings ▸ Fifty-first round 1,
//! question 351). It lives here, not in ldh-check, because ldh-check holds
//! no evaluator and this crate depends on it; the verb only renders.

use ldh_check::{
    CheckOptions, GameCheck, ParsedGame, SourceFile, SourcesReport, TargetError, parse_game,
};

use crate::const_check::constant_faults;

/// Checks `sources` as one game, as `ldh_check::check_sources` does, and
/// adds a D-LET-FAULTS for each top-level constant whose evaluation faults
/// once the checker found no error: a warning `--deny-warnings` promoted
/// is none, and a file with syntax errors has nothing checked. The faults
/// join the other diagnostics in file order (the order `sources` gives)
/// and then source order.
pub fn check_game(
    sources: &[SourceFile],
    options: &CheckOptions,
) -> Result<SourcesReport, TargetError> {
    let game = parse_game(sources, options)?;
    Ok(check_parsed(&game, sources).report)
}

/// [`check_game`] of `game`, the parse of `sources`, keeping the checked
/// program for a host that goes on to read it.
pub fn check_parsed<'a>(game: &'a ParsedGame, sources: &[SourceFile]) -> GameCheck<'a> {
    let mut check = game.check();
    // Computes nothing for a program the checker refused (with an error
    // of its own, before `--deny-warnings` promotes any): its typed AST is
    // not runnable.
    let faults = check
        .checked
        .as_ref()
        .map(constant_faults)
        .unwrap_or_default();
    if faults.is_empty() {
        return check;
    }
    let diagnostics = &mut check.report.diagnostics;
    diagnostics.extend(faults);
    let file_order = |name: &str| sources.iter().position(|s| s.name == name);
    diagnostics.sort_by_key(|d| (file_order(&d.primary.file), d.primary.start));
    check
}
