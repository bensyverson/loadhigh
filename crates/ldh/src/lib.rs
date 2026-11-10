//! The library behind the `ldh` executable: argument parsing, reading the
//! files a PATH means, and each built verb's run and rendering, so
//! `main.rs` only prints what [`run`] returns (07 ▸ Rust workspace: a
//! library and a thin executable). A host crate: it reads files; the core
//! crates it calls do not, and they hold the decisions.
//!
//! Every error ends as a [`error::CliError`]: its two lines on stderr and,
//! with `--json`, also the envelope on stdout (gbcli prints an op's error
//! the same way).

pub mod args;
pub mod check;
pub mod envelope;
pub mod error;
pub mod rev;
pub mod sources;

use std::ffi::OsString;

use ldh_check::CheckOptions;
use ldh_diag::text::Color;
use ldh_help::ExitCode;

use crate::args::{CheckArgs, Command};
use crate::error::CliError;

/// What one invocation prints and how it exits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit: ExitCode,
}

/// Runs `ldh` on the arguments after the program name, as the OS gave them.
pub fn run(args: &[OsString]) -> Output {
    let json = args::wants_json(args);
    let result = match args::parse(args) {
        Ok(Command::Primer) => Ok(Output::stdout(ldh_help::primer(), ExitCode::Success)),
        Ok(Command::Help { words, json }) => help(&words, json),
        Ok(Command::Check(a)) => check_verb(&a),
        Ok(Command::NotBuilt(verb)) => Err(CliError::not_built(verb)),
        Err(e) => Err(e.into()),
    };
    result.unwrap_or_else(|e| Output::error(&e, json))
}

/// `ldh help`: a page on stdout, or with `--json` the page enveloped.
fn help(words: &[String], json: bool) -> Result<Output, CliError> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let page = ldh_help::help(&words)?;
    let text = if json {
        envelope::ok(&page)
    } else {
        page.text()
    };
    Ok(Output::stdout(text, ExitCode::Success))
}

fn check_verb(a: &CheckArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let sources = sources::load(path)?;
    let options = CheckOptions {
        target: a.target,
        deny_warnings: a.deny_warnings,
    };
    let report = ldh_check::check_sources(&sources, &options)?;
    let files = check::revs(&sources);
    let color = if a.color { Color::Always } else { Color::Never };
    let text = if a.json {
        check::json(&report, &files)
    } else {
        check::text(&report, &files, color)
    };
    Ok(Output::stdout(text, check::exit_code(&report)))
}

impl Output {
    fn stdout(stdout: String, exit: ExitCode) -> Output {
        Output {
            stdout,
            stderr: String::new(),
            exit,
        }
    }

    /// The error's two lines on stderr; with `--json`, the envelope too.
    fn error(e: &CliError, json: bool) -> Output {
        Output {
            stdout: if json {
                envelope::error(e)
            } else {
                String::new()
            },
            stderr: e.text(),
            exit: e.exit_code(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(args: &[&str]) -> Output {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        run(&args)
    }

    #[test]
    fn the_primer_and_help_go_to_stdout_with_exit_0() {
        let o = r(&[]);
        assert_eq!(o.stdout, ldh_help::primer());
        assert_eq!((o.stderr.as_str(), o.exit), ("", ExitCode::Success));
        let o = r(&["help", "check"]);
        assert_eq!(o.stdout, ldh_help::help(&["check"]).unwrap().text());
    }

    #[test]
    fn a_help_error_goes_to_stderr_and_with_json_to_stdout_as_well() {
        let o = r(&["help", "trap"]);
        assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Usage));
        assert!(
            o.stderr
                .starts_with("ldh: bad_request: no help topic `trap`\n"),
            "{}",
            o.stderr
        );
        let o = r(&["help", "trap", "--json"]);
        assert_eq!(o.exit, ExitCode::Usage);
        assert!(o.stderr.starts_with("ldh: bad_request: "), "{}", o.stderr);
        assert!(
            o.stdout
                .starts_with("{\"ok\":false,\"error\":{\"code\":\"bad_request\""),
            "{}",
            o.stdout
        );
    }

    #[test]
    fn usage_and_not_built_errors_go_to_stderr_with_exit_2_and_a_remedy() {
        for args in [&["frob"][..], &["run"][..], &["check", "a", "b"][..]] {
            let o = r(args);
            assert_eq!(
                (o.stdout.as_str(), o.exit),
                ("", ExitCode::Usage),
                "{args:?}"
            );
            assert!(o.stderr.contains("\nremedy: "), "{}", o.stderr);
        }
    }

    #[test]
    fn a_missing_check_path_is_exit_4_on_stderr() {
        let o = r(&["check", "/nonexistent/ldh/path"]);
        assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Unreadable));
        assert!(
            o.stderr
                .starts_with("ldh: source_unreadable: no file or directory"),
            "{}",
            o.stderr
        );
    }
}
