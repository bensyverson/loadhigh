//! `ldh`'s own errors, as it prints them: one line `ldh: CODE: message`,
//! then `remedy: next command`, on stderr; with `--json`, also as the
//! envelope's `error` on stdout (rulings ▸ Twenty-eighth round 2). Every
//! error a verb can end with becomes a [`CliError`] here, so each has a
//! code, an exit and a remedy.

use ldh_check::{ListError, TargetError};
use ldh_help::{ErrorCode, ExitCode, HelpError, Verb};
use ldh_target::Target;
use serde::Serialize;

use crate::args::UsageError;
use crate::sources::LoadError;

/// One CLI error: the envelope's `error` object, field for field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CliError {
    pub code: ErrorCode,
    pub exit: u8,
    pub message: String,
    pub remedy: String,
}

impl CliError {
    pub fn new(code: ErrorCode, message: impl Into<String>, remedy: impl Into<String>) -> Self {
        CliError {
            code,
            exit: code.exit().code(),
            message: message.into(),
            remedy: remedy.into(),
        }
    }

    pub fn exit_code(&self) -> ExitCode {
        self.code.exit()
    }

    /// The two lines `ldh` prints on stderr.
    pub fn text(&self) -> String {
        format!(
            "ldh: {}: {}\nremedy: {}\n",
            self.code.name(),
            self.message,
            self.remedy
        )
    }

    /// `ldh VERB`, a verb this `ldh` has not built.
    pub fn not_built(verb: Verb) -> Self {
        CliError::new(
            ErrorCode::NotBuilt,
            format!("ldh {} is not built yet", verb.name()),
            format!(
                "built verbs: {}; `ldh` lists what each does",
                Verb::built().join(", ")
            ),
        )
    }
}

/// The targets this `ldh` builds, comma-separated.
fn targets() -> String {
    let names: Vec<&str> = Target::ALL.iter().map(|t| t.name()).collect();
    names.join(", ")
}

impl From<UsageError> for CliError {
    fn from(e: UsageError) -> Self {
        let bad = ErrorCode::BadRequest;
        match e {
            UsageError::UnknownVerb { word } => {
                let names: Vec<&str> = Verb::ALL.iter().map(|v| v.name()).collect();
                CliError::new(
                    bad,
                    format!("unknown verb `{word}`"),
                    format!("`ldh` lists the verbs: {}", names.join(", ")),
                )
            }
            UsageError::UnknownFlag { verb, flag } => CliError::new(
                bad,
                format!("`ldh {}` has no flag {flag}", verb.name()),
                format!("`ldh {} --help` lists its flags", verb.name()),
            ),
            UsageError::ExtraArgument { verb, arg } => CliError::new(
                bad,
                format!("`ldh {}` takes one PATH; got `{arg}` too", verb.name()),
                format!("`ldh {} --help` shows the usage", verb.name()),
            ),
            UsageError::MissingValue { verb, flag } => CliError::new(
                bad,
                format!("`ldh {} {flag}` needs a value", verb.name()),
                format!("`ldh {} --help` lists its flags", verb.name()),
            ),
            UsageError::NotUtf8 { arg } => CliError::new(
                bad,
                format!("an argument is not UTF-8: {arg}"),
                "rename the file or folder in UTF-8, or pass its directory",
            ),
            UsageError::UnknownTarget { given } => CliError::new(
                bad,
                format!("no target `{given}`"),
                format!(
                    "this ldh builds: {}; pass --target {}, or leave it out for the game's target:",
                    targets(),
                    targets()
                ),
            ),
        }
    }
}

impl From<HelpError> for CliError {
    fn from(e: HelpError) -> Self {
        CliError::new(e.code(), e.message(), e.remedy())
    }
}

impl From<TargetError> for CliError {
    fn from(e: TargetError) -> Self {
        match e {
            TargetError::NotDeclared { given, declared } => CliError::new(
                ErrorCode::BadRequest,
                format!("the game declares target: {declared}, not {given}"),
                format!("pass --target {declared}, or leave it out"),
            ),
            TargetError::UnknownInManifest { file, written } => CliError::new(
                ErrorCode::UnknownTarget,
                format!("{file} declares target: {written}, which this ldh does not build"),
                format!(
                    "this ldh builds: {}; set the game's target: to one",
                    targets()
                ),
            ),
        }
    }
}

impl From<LoadError> for CliError {
    fn from(e: LoadError) -> Self {
        let unreadable = ErrorCode::SourceUnreadable;
        match e {
            LoadError::Missing { path } => CliError::new(
                unreadable,
                format!("no file or directory `{path}`"),
                "give a game directory or a .ldh file; with no PATH, ldh uses .",
            ),
            LoadError::NotLdh { path } => CliError::new(
                ErrorCode::BadRequest,
                format!("`{path}` is not a .ldh file"),
                "give a game directory or a .ldh file",
            ),
            LoadError::Unreadable { path, why } => CliError::new(
                unreadable,
                format!("cannot read `{path}`: {why}"),
                "check the path's permissions",
            ),
            LoadError::NotUtf8 { path } => CliError::new(
                unreadable,
                format!("`{path}` is not UTF-8 text"),
                "save the file as UTF-8",
            ),
            LoadError::List(ListError::NoSources { dir }) => CliError::new(
                unreadable,
                format!("no .ldh file under `{dir}`"),
                "give the game's directory, or a .ldh file (hidden folders are skipped)",
            ),
            LoadError::List(ListError::Unlistable { dir, error }) => CliError::new(
                unreadable,
                format!("cannot read `{dir}`: {error}"),
                "check the folder's permissions",
            ),
            LoadError::List(ListError::LinkLoop { link, target }) => CliError::new(
                unreadable,
                format!(
                    "the folder link `{link}` leads back to `{target}`, which is already being checked"
                ),
                "remove the link, or check the folder it leads to on its own",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_usage_and_load_error_has_a_code_a_message_and_a_remedy() {
        let errors: Vec<CliError> = vec![
            UsageError::UnknownVerb {
                word: "frob".into(),
            }
            .into(),
            UsageError::UnknownFlag {
                verb: Verb::Check,
                flag: "--x".into(),
            }
            .into(),
            UsageError::ExtraArgument {
                verb: Verb::Check,
                arg: "b".into(),
            }
            .into(),
            UsageError::MissingValue {
                verb: Verb::Check,
                flag: "--target".into(),
            }
            .into(),
            UsageError::NotUtf8 {
                arg: "\"\\xFF\"".into(),
            }
            .into(),
            UsageError::UnknownTarget {
                given: "nes".into(),
            }
            .into(),
            LoadError::Missing { path: "p".into() }.into(),
            LoadError::NotLdh { path: "p".into() }.into(),
            LoadError::NotUtf8 { path: "p".into() }.into(),
            LoadError::Unreadable {
                path: "p".into(),
                why: "denied".into(),
            }
            .into(),
            LoadError::List(ListError::NoSources { dir: "p".into() }).into(),
            LoadError::List(ListError::LinkLoop {
                link: "p/l".into(),
                target: "p".into(),
            })
            .into(),
            TargetError::UnknownInManifest {
                file: "g.ldh".into(),
                written: "nes".into(),
            }
            .into(),
            CliError::not_built(Verb::Run),
        ];
        for e in errors {
            let text = e.text();
            assert!(
                text.starts_with(&format!("ldh: {}: ", e.code.name())),
                "{text}"
            );
            assert_eq!(text.lines().count(), 2, "{text}");
            assert!(text.contains("\nremedy: "), "{text}");
            assert!(!e.remedy.is_empty() && !e.message.is_empty(), "{text}");
            assert_eq!(e.exit, e.exit_code().code());
        }
    }

    #[test]
    fn usage_errors_exit_2_and_load_errors_4_but_a_file_that_is_not_ldh_is_usage() {
        let e: CliError = UsageError::UnknownVerb { word: "x".into() }.into();
        assert_eq!(e.exit_code(), ExitCode::Usage);
        let e: CliError = LoadError::Missing { path: "x".into() }.into();
        assert_eq!(e.exit_code(), ExitCode::Unreadable);
        let e: CliError = LoadError::NotLdh { path: "x".into() }.into();
        assert_eq!(e.exit_code(), ExitCode::Usage);
    }
}
