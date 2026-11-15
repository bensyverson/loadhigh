//! `ldh check`'s rendering: what [`ldh_check::check_sources`] found, and
//! once it found no error, the constants ldh-interp cannot compute
//! ([`ldh_interp::constant_faults`]), as text or as the `--json` envelope's
//! result, with each file's rev. Every decision (which files, which
//! target, what counts as an error, which constant faults) is the core's;
//! this module only wires and prints it.

use ldh_check::{SourceFile, SourcesReport};
use ldh_diag::Severity;
use ldh_diag::json::JsonReport;
use ldh_diag::text::{Color, render_all};
use ldh_help::ExitCode;
use serde::Serialize;

use crate::envelope;
use crate::rev::rev;

/// One file checked, and its revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileRev {
    pub file: String,
    pub rev: String,
}

/// The revision of each source, in order: the hash of its raw bytes, a
/// leading byte-order mark included.
pub fn revs(sources: &[SourceFile]) -> Vec<FileRev> {
    sources
        .iter()
        .map(|s| FileRev {
            file: s.name.clone(),
            rev: rev(s.text.as_bytes()),
        })
        .collect()
}

/// The `--json` result: the target, the files and their revs, then the
/// diagnostics by severity as ldh-diag groups them.
#[derive(Serialize)]
struct JsonCheck<'a> {
    target: &'a str,
    files: &'a [FileRev],
    #[serde(flatten)]
    report: JsonReport<'a>,
}

/// Adds to `report` a D-LET-FAULTS for each top-level constant whose
/// evaluation faults (rulings ▸ Fifty-first round 1, question 351), in
/// file order and then source order with the rest, once the check found
/// no error of its own: a warning `--deny-warnings` promoted is none.
/// `check_sources` keeps neither its parses nor its typed AST, so both are
/// made again for the evaluation, as `ldh run`'s are (game.rs).
pub fn add_constant_faults(sources: &[SourceFile], report: &mut SourcesReport) {
    if report
        .diagnostics
        .iter()
        .any(|d| d.code.severity() == Severity::Error)
    {
        return;
    }
    let parses: Vec<ldh_syntax::Parse> = sources
        .iter()
        .map(|s| ldh_syntax::check(&s.name, &s.text))
        .collect();
    let checked = ldh_check::check(&parses);
    let faults = ldh_interp::constant_faults(&checked);
    if faults.is_empty() {
        return;
    }
    report.diagnostics.extend(faults);
    let file_order = |name: &str| sources.iter().position(|s| s.name == name);
    report
        .diagnostics
        .sort_by_key(|d| (file_order(&d.primary.file), d.primary.start));
}

/// 1 when the check found an error, else 0.
pub fn exit_code(report: &SourcesReport) -> ExitCode {
    if report.has_errors() {
        ExitCode::No
    } else {
        ExitCode::Success
    }
}

/// The diagnostics in ldh-diag's text form, then one `rev FILE h-…` line
/// per file (gbcli's row grammar: no colon).
pub fn text(report: &SourcesReport, files: &[FileRev], color: Color) -> String {
    let mut out = render_all(&report.diagnostics, color);
    for f in files {
        out.push_str(&format!("rev {} {}\n", f.file, f.rev));
    }
    out
}

/// The envelope, one line.
pub fn json(report: &SourcesReport, files: &[FileRev]) -> String {
    envelope::ok(&JsonCheck {
        target: report.target.name(),
        files,
        report: JsonReport::new(&report.diagnostics),
    })
}
