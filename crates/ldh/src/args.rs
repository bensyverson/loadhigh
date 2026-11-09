//! The command line, parsed: argv to a typed [`Command`] or a
//! [`UsageError`] (exit 2). Hand-written over the arguments, as 07 ▸
//! Dependencies rules: no argument-parsing crate.

use std::fmt::Write;

use ldh_help::{ExitCode, Verb};

/// What an `ldh` invocation asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Bare `ldh`, or `ldh --help`.
    Primer,
    /// `ldh help <words…> [--json]`, `ldh <verb> --help`.
    Help {
        words: Vec<String>,
        json: bool,
    },
    Check(CheckArgs),
    /// A verb of 07 that this `ldh` has not built.
    NotBuilt(Verb),
}

/// `ldh check [PATH] [--deny-warnings] [--json]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckArgs {
    pub path: Option<String>,
    pub deny_warnings: bool,
    pub json: bool,
}

/// An invocation `ldh` cannot run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageError {
    UnknownVerb {
        word: String,
    },
    UnknownFlag {
        verb: Verb,
        flag: String,
    },
    /// A second positional argument where the verb takes one.
    ExtraArgument {
        verb: Verb,
        arg: String,
    },
}

const HELP_FLAGS: [&str; 2] = ["--help", "-h"];
const JSON: &str = "--json";
const DENY_WARNINGS: &str = "--deny-warnings";

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, UsageError> {
    let Some((first, rest)) = args.split_first() else {
        return Ok(Command::Primer);
    };
    if HELP_FLAGS.contains(&first.as_str()) && rest.is_empty() {
        return Ok(Command::Primer);
    }
    let verb = Verb::from_name(first).ok_or_else(|| UsageError::UnknownVerb {
        word: first.clone(),
    })?;
    if !verb.is_built() {
        return Ok(Command::NotBuilt(verb));
    }
    let json = rest.iter().any(|a| a == JSON);
    if verb != Verb::Help && rest.iter().any(|a| HELP_FLAGS.contains(&a.as_str())) {
        return Ok(Command::Help {
            words: vec![verb.name().to_owned()],
            json,
        });
    }
    match verb {
        Verb::Help => help(rest, json),
        Verb::Check => check(rest),
        // Every built verb has an arm above; an unbuilt one returned early.
        _ => Ok(Command::NotBuilt(verb)),
    }
}

fn is_flag(arg: &str) -> bool {
    arg.starts_with('-') && arg.len() > 1
}

fn help(rest: &[String], json: bool) -> Result<Command, UsageError> {
    if rest.iter().any(|a| HELP_FLAGS.contains(&a.as_str())) {
        return Ok(Command::Help {
            words: vec![Verb::Help.name().to_owned()],
            json,
        });
    }
    let mut words = Vec::new();
    for arg in rest {
        if arg == JSON {
            continue;
        }
        if is_flag(arg) {
            return Err(UsageError::UnknownFlag {
                verb: Verb::Help,
                flag: arg.clone(),
            });
        }
        words.push(arg.clone());
    }
    Ok(Command::Help { words, json })
}

fn check(rest: &[String]) -> Result<Command, UsageError> {
    let mut out = CheckArgs::default();
    for arg in rest {
        match arg.as_str() {
            JSON => out.json = true,
            DENY_WARNINGS => out.deny_warnings = true,
            a if is_flag(a) => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Check,
                    flag: arg.clone(),
                });
            }
            _ if out.path.is_some() => {
                return Err(UsageError::ExtraArgument {
                    verb: Verb::Check,
                    arg: arg.clone(),
                });
            }
            _ => out.path = Some(arg.clone()),
        }
    }
    Ok(Command::Check(out))
}

impl UsageError {
    pub const fn exit_code(&self) -> ExitCode {
        ExitCode::Usage
    }

    /// The error as `ldh` prints it on stderr: what happened, then the
    /// command that helps.
    pub fn text(&self) -> String {
        let mut out = String::new();
        match self {
            UsageError::UnknownVerb { word } => {
                let _ = writeln!(out, "ldh: unknown verb `{word}`");
                let names: Vec<&str> = Verb::ALL.iter().map(|v| v.name()).collect();
                wrapped(&mut out, "verbs: ", &names);
                out.push_str("remedy: ldh (no arguments) shows what each does\n");
            }
            UsageError::UnknownFlag { verb, flag } => {
                let verb = verb.name();
                let _ = writeln!(out, "ldh {verb}: no flag {flag}");
                let _ = writeln!(out, "remedy: ldh {verb} --help lists its flags");
            }
            UsageError::ExtraArgument { verb, arg } => {
                let verb = verb.name();
                let _ = writeln!(out, "ldh {verb}: one PATH only; got `{arg}` too");
                let _ = writeln!(out, "remedy: ldh {verb} --help shows the usage");
            }
        }
        out
    }
}

/// Where a list in an error wraps.
const WIDTH: usize = 80;

/// `label` then `items` comma-separated, wrapped at [`WIDTH`] with the
/// continuation lines indented two spaces.
fn wrapped(out: &mut String, label: &str, items: &[&str]) {
    let mut line = label.to_owned();
    let mut fresh = true;
    for (i, item) in items.iter().enumerate() {
        let comma = if i + 1 < items.len() { "," } else { "" };
        let piece = format!("{item}{comma}");
        if !fresh && line.len() + 1 + piece.len() > WIDTH {
            let _ = writeln!(out, "{line}");
            line = "  ".to_owned();
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line.push_str(&piece);
        fresh = false;
    }
    let _ = writeln!(out, "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, UsageError> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        parse(&args)
    }

    fn help(words: &[&str], json: bool) -> Command {
        Command::Help {
            words: words.iter().map(|w| w.to_string()).collect(),
            json,
        }
    }

    #[test]
    fn bare_and_help_flags_give_the_primer() {
        assert_eq!(p(&[]), Ok(Command::Primer));
        assert_eq!(p(&["--help"]), Ok(Command::Primer));
        assert_eq!(p(&["-h"]), Ok(Command::Primer));
    }

    #[test]
    fn help_takes_words_and_json_anywhere() {
        assert_eq!(p(&["help"]), Ok(help(&[], false)));
        assert_eq!(
            p(&["help", "recipes", "jump"]),
            Ok(help(&["recipes", "jump"], false))
        );
        assert_eq!(p(&["help", "--json", "codes"]), Ok(help(&["codes"], true)));
        assert_eq!(p(&["help", "codes", "--json"]), Ok(help(&["codes"], true)));
        assert_eq!(p(&["HELP", "codes"]), Ok(help(&["codes"], false)));
    }

    #[test]
    fn verb_help_is_help_on_the_verb() {
        assert_eq!(p(&["check", "--help"]), Ok(help(&["check"], false)));
        assert_eq!(p(&["check", "x.ldh", "-h"]), Ok(help(&["check"], false)));
        assert_eq!(p(&["help", "--help"]), Ok(help(&["help"], false)));
        assert_eq!(
            p(&["check", "--json", "--help"]),
            Ok(help(&["check"], true))
        );
    }

    #[test]
    fn check_takes_one_path_and_two_flags() {
        assert_eq!(p(&["check"]), Ok(Command::Check(CheckArgs::default())));
        assert_eq!(
            p(&["check", "--deny-warnings", "pong", "--json"]),
            Ok(Command::Check(CheckArgs {
                path: Some("pong".into()),
                deny_warnings: true,
                json: true,
            }))
        );
    }

    #[test]
    fn check_refuses_a_second_path_and_an_unknown_flag() {
        assert_eq!(
            p(&["check", "a", "b"]),
            Err(UsageError::ExtraArgument {
                verb: Verb::Check,
                arg: "b".into()
            })
        );
        assert_eq!(
            p(&["check", "--nope"]),
            Err(UsageError::UnknownFlag {
                verb: Verb::Check,
                flag: "--nope".into()
            })
        );
        assert_eq!(
            p(&["help", "--nope"]),
            Err(UsageError::UnknownFlag {
                verb: Verb::Help,
                flag: "--nope".into()
            })
        );
    }

    #[test]
    fn an_unbuilt_verb_is_not_built_whatever_follows() {
        assert_eq!(
            p(&["run", "g.ldh", "--ticks", "9"]),
            Ok(Command::NotBuilt(Verb::Run))
        );
        assert_eq!(p(&["new", "--help"]), Ok(Command::NotBuilt(Verb::New)));
    }

    #[test]
    fn an_unknown_verb_or_leading_flag_is_a_usage_error() {
        assert_eq!(
            p(&["frob"]),
            Err(UsageError::UnknownVerb {
                word: "frob".into()
            })
        );
        assert_eq!(
            p(&["--json"]),
            Err(UsageError::UnknownVerb {
                word: "--json".into()
            })
        );
    }

    #[test]
    fn every_usage_error_names_a_remedy() {
        for e in [
            UsageError::UnknownVerb {
                word: "frob".into(),
            },
            UsageError::UnknownFlag {
                verb: Verb::Check,
                flag: "--x".into(),
            },
            UsageError::ExtraArgument {
                verb: Verb::Check,
                arg: "b".into(),
            },
        ] {
            let text = e.text();
            assert!(text.starts_with("ldh"), "{text}");
            assert!(text.contains("\nremedy: "), "{text}");
            assert!(text.ends_with('\n'), "{text}");
            assert_eq!(e.exit_code(), ExitCode::Usage);
        }
    }
}
