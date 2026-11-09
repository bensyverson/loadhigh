//! The library behind the `ldh` executable: argument parsing, which files a
//! PATH means, and each built verb's run and rendering, so `main.rs` only
//! prints what [`run`] returns (07 ▸ Rust workspace: library + thin
//! executable). A host crate: it reads files; the core crates it calls do
//! not.

pub mod args;
pub mod check;
pub mod rev;
pub mod sources;

use ldh_help::{ExitCode, HelpError, Layer, Verb};

use crate::args::{CheckArgs, Command};

/// What one invocation prints and how it exits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit: ExitCode,
}

/// Runs `ldh` on the arguments after the program name.
pub fn run(args: &[String]) -> Output {
    match args::parse(args) {
        Ok(Command::Primer) => Output::stdout(ldh_help::primer(), ExitCode::Success),
        Ok(Command::Help { words, json }) => help(&words, json),
        Ok(Command::Check(a)) => check_verb(&a),
        Ok(Command::NotBuilt(verb)) => {
            let e = HelpError::NotBuilt {
                layer: Layer::Verb { verb: verb.name() },
            };
            Output::stderr(e.text(), ExitCode::Usage)
        }
        Err(e) => Output::stderr(e.text(), e.exit_code()),
    }
}

/// `ldh help`: a page on stdout; an error on stderr, or with `--json` as
/// the typed error on stdout, since the JSON is the result either way.
fn help(words: &[String], json: bool) -> Output {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match (ldh_help::help(&words), json) {
        (Ok(page), false) => Output::stdout(page.text(), ExitCode::Success),
        (Ok(page), true) => Output::stdout(json_line(&page), ExitCode::Success),
        (Err(e), false) => Output::stderr(e.text(), ExitCode::Usage),
        (Err(e), true) => Output::stdout(json_line(&e), ExitCode::Usage),
    }
}

fn check_verb(a: &CheckArgs) -> Output {
    let path = a.path.as_deref().unwrap_or(".");
    let sources = match sources::load(path) {
        Ok(s) => s,
        Err(e) => return Output::stderr(e.text(Verb::Check.name()), e.exit_code()),
    };
    let report = check::check(&sources, a.deny_warnings);
    let text = if a.json { report.json() } else { report.text() };
    Output::stdout(text, report.exit_code())
}

fn json_line(value: &impl serde::Serialize) -> String {
    // The help types hold only strings, integers and enums.
    let mut out = serde_json::to_string(value).expect("help serializes");
    out.push('\n');
    out
}

impl Output {
    fn stdout(stdout: String, exit: ExitCode) -> Output {
        Output {
            stdout,
            stderr: String::new(),
            exit,
        }
    }

    fn stderr(stderr: String, exit: ExitCode) -> Output {
        Output {
            stdout: String::new(),
            stderr,
            exit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(args: &[&str]) -> Output {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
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
    fn a_help_error_goes_to_stderr_with_exit_2_or_to_stdout_as_json() {
        let o = r(&["help", "trap"]);
        assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Usage));
        assert!(
            o.stderr.starts_with("unknown help topic `trap`"),
            "{}",
            o.stderr
        );
        let o = r(&["help", "trap", "--json"]);
        assert_eq!((o.stderr.as_str(), o.exit), ("", ExitCode::Usage));
        assert!(
            o.stdout.starts_with("{\"kind\":\"unknown-topic\""),
            "{}",
            o.stdout
        );
    }

    #[test]
    fn usage_and_not_built_errors_go_to_stderr_with_exit_2() {
        for args in [&["frob"][..], &["run"][..], &["check", "a", "b"][..]] {
            let o = r(args);
            assert_eq!(
                (o.stdout.as_str(), o.exit),
                ("", ExitCode::Usage),
                "{args:?}"
            );
            assert!(
                o.stderr.contains("remedy: ") || o.stderr.contains("built verbs: "),
                "{}",
                o.stderr
            );
        }
    }

    #[test]
    fn a_missing_check_path_is_exit_4_on_stderr() {
        let o = r(&["check", "/nonexistent/ldh/path"]);
        assert_eq!((o.stdout.as_str(), o.exit), ("", ExitCode::Unreadable));
        assert!(
            o.stderr.starts_with("ldh check: no file or directory"),
            "{}",
            o.stderr
        );
    }
}
