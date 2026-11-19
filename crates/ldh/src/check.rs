//! `ldh check`'s rendering: what [`ldh_interp::check_game`] found (the
//! checker's diagnostics and, once it found no error, the constants that
//! cannot be computed), as text or as the `--json` envelope's result, with
//! each file's rev. Every decision (which files, which target, what counts
//! as an error, when the constants are computed and which fault) is the
//! core's; this module only prints it.

use ldh_check::{SourceFile, SourcesReport};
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
