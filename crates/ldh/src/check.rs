//! `ldh check`'s rendering: what [`ldh_check::check_sources`] found, as
//! text or as the `--json` envelope's result, with each file's rev. Every
//! decision (which files, which target, what counts as an error) is the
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

#[cfg(test)]
mod tests {
    use super::*;
    use ldh_check::{CheckOptions, check_sources};

    // A wider value stored narrower: `hp - dmg` on two `u8`s is a `u8` under
    // the hard line (rulings ▸ Fifty-second round 1), so it no longer narrows.
    const TYPE_ERROR: &str = "var hp: u8 = 30\nproc heal(total: u16) {\n  hp = total\n}\n";

    fn checked(text: &str) -> (SourcesReport, Vec<FileRev>) {
        let sources = [SourceFile {
            name: "g.ldh".into(),
            text: text.into(),
        }];
        let report = check_sources(&sources, &CheckOptions::default()).unwrap();
        (report, revs(&sources))
    }

    #[test]
    fn text_is_the_diagnostics_then_a_rev_row_per_file() {
        let (r, files) = checked(TYPE_ERROR);
        let out = text(&r, &files, Color::Never);
        assert!(out.starts_with("g.ldh:3:3 "), "{out}");
        assert!(out.ends_with(&format!("rev g.ldh {}\n", rev(TYPE_ERROR.as_bytes()))));
        assert_eq!(exit_code(&r), ExitCode::No);
    }

    #[test]
    fn json_is_the_envelope_with_target_files_and_severity_groups() {
        let (r, files) = checked(TYPE_ERROR);
        let out = json(&r, &files);
        assert!(out.ends_with('\n') && out.lines().count() == 1, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["result"]["target"], "dmg");
        assert_eq!(v["result"]["files"][0]["file"], "g.ldh");
        assert_eq!(v["result"]["errors"][0]["code"], "D-NARROWING");
        assert!(v["result"]["warnings"].as_array().unwrap().is_empty());
    }
}
