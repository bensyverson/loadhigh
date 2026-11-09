//! `ldh check`: sources in, a [`CheckReport`] out, rendered as text or
//! `--json`, and the exit code it means (07 ▸ Verbs: 0 no errors, 1 errors;
//! warnings never change it unless `--deny-warnings`).

use ldh_diag::json::JsonReport;
use ldh_diag::text::{Color, render_all};
use ldh_diag::{Diagnostic, Severity};
use ldh_help::ExitCode;
use serde::Serialize;

use crate::rev::rev;
use crate::sources::Source;

/// One file checked, and its revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileRev {
    pub file: String,
    pub rev: String,
}

/// What `ldh check` found.
#[derive(Debug, Clone)]
pub struct CheckReport {
    pub files: Vec<FileRev>,
    /// In file order, then source order; a denied warning is an error here.
    pub diagnostics: Vec<Diagnostic>,
}

/// The `--json` shape: the files and their revs, then the diagnostics by
/// severity as ldh-diag groups them.
#[derive(Serialize)]
struct JsonCheck<'a> {
    files: &'a [FileRev],
    #[serde(flatten)]
    report: JsonReport<'a>,
}

/// Checks `sources` as one game. A file with syntax errors reports those;
/// the checker runs only when every file parses, so a broken parse never
/// cascades into type errors (as the help crate's example check does).
pub fn check(sources: &[Source], deny_warnings: bool) -> CheckReport {
    let files = sources
        .iter()
        .map(|s| FileRev {
            file: s.name.clone(),
            rev: rev(s.text.as_bytes()),
        })
        .collect();
    let parses: Vec<ldh_syntax::Parse> = sources
        .iter()
        .map(|s| ldh_syntax::check(&s.name, &s.text))
        .collect();
    let syntax: Vec<Diagnostic> = parses.iter().flat_map(|p| p.errors().to_vec()).collect();
    let mut diagnostics = if syntax.is_empty() {
        ldh_check::check(&parses).diagnostics
    } else {
        syntax
    };
    if deny_warnings {
        for d in &mut diagnostics {
            if d.severity == Severity::Warning {
                d.severity = Severity::Error;
            }
        }
    }
    CheckReport { files, diagnostics }
}

impl CheckReport {
    /// 1 when any error is reported, else 0.
    pub fn exit_code(&self) -> ExitCode {
        if self
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            ExitCode::No
        } else {
            ExitCode::Success
        }
    }

    /// The diagnostics in ldh-diag's text form, then one `rev:` line per
    /// file.
    pub fn text(&self) -> String {
        let mut out = render_all(&self.diagnostics, Color::Never);
        for f in &self.files {
            out.push_str(&format!("rev: {} {}\n", f.file, f.rev));
        }
        out
    }

    /// One line of JSON and a newline.
    pub fn json(&self) -> String {
        let value = JsonCheck {
            files: &self.files,
            report: JsonReport::new(&self.diagnostics),
        };
        // Strings, integers and string-keyed structs always serialize.
        let mut out = serde_json::to_string(&value).expect("a check report serializes");
        out.push('\n');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  count = count + 1\n  goto Play\n}\nstart Play\n";
    const WARNING: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  goto Play\n  count = 1\n}\nstart Play\n";
    const TYPE_ERROR: &str = "var hp: u8 = 30\nproc strike(dmg: u8) {\n  hp = hp - dmg\n}\n";

    fn src(name: &str, text: &str) -> Source {
        Source {
            name: name.into(),
            text: text.into(),
        }
    }

    fn codes(r: &CheckReport) -> Vec<(&str, Severity)> {
        r.diagnostics
            .iter()
            .map(|d| (d.code.name(), d.severity))
            .collect()
    }

    #[test]
    fn a_clean_game_exits_0_and_prints_only_revs() {
        let r = check(&[src("g.ldh", CLEAN)], false);
        assert!(r.diagnostics.is_empty(), "{:?}", codes(&r));
        assert_eq!(r.exit_code(), ExitCode::Success);
        assert_eq!(r.text(), format!("rev: g.ldh {}\n", rev(CLEAN.as_bytes())));
    }

    #[test]
    fn an_error_exits_1() {
        let r = check(&[src("g.ldh", TYPE_ERROR)], false);
        assert_eq!(codes(&r), [("D-NARROWING", Severity::Error)]);
        assert_eq!(r.exit_code(), ExitCode::No);
        assert!(r.text().starts_with("g.ldh:3:3 "), "{}", r.text());
    }

    #[test]
    fn a_warning_exits_0_unless_denied_when_it_is_an_error() {
        let r = check(&[src("g.ldh", WARNING)], false);
        assert_eq!(codes(&r), [("W-UNREACHABLE", Severity::Warning)]);
        assert_eq!(r.exit_code(), ExitCode::Success);
        let r = check(&[src("g.ldh", WARNING)], true);
        assert_eq!(codes(&r), [("W-UNREACHABLE", Severity::Error)]);
        assert_eq!(r.exit_code(), ExitCode::No);
    }

    #[test]
    fn syntax_errors_report_alone() {
        let r = check(&[src("a.ldh", TYPE_ERROR), src("b.ldh", "var = \n")], false);
        assert!(!r.diagnostics.is_empty());
        assert!(
            r.diagnostics.iter().all(|d| d.primary.file == "b.ldh"),
            "{:?}",
            codes(&r)
        );
        assert_eq!(r.exit_code(), ExitCode::No);
    }

    #[test]
    fn files_are_checked_together_and_each_has_a_rev_in_order() {
        let a = "var hp: u8 = 30\n";
        let b = "proc heal() {\n  hp = hp + 1\n}\n";
        let r = check(&[src("a.ldh", a), src("b.ldh", b)], false);
        assert!(r.diagnostics.is_empty(), "{:?}", codes(&r));
        let files: Vec<&str> = r.files.iter().map(|f| f.file.as_str()).collect();
        assert_eq!(files, ["a.ldh", "b.ldh"]);
        assert_eq!(r.files[1].rev, rev(b.as_bytes()));
    }

    #[test]
    fn json_is_one_line_with_files_and_severity_groups() {
        let r = check(&[src("g.ldh", TYPE_ERROR)], false);
        let out = r.json();
        assert!(out.ends_with('\n') && out.lines().count() == 1, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["files"][0]["file"], "g.ldh");
        assert_eq!(v["errors"][0]["code"], "D-NARROWING");
        assert!(v["warnings"].as_array().unwrap().is_empty());
        assert!(v["lints"].as_array().unwrap().is_empty());
    }
}
