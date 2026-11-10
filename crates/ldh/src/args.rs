//! The command line, parsed: argv to a typed [`Command`] or a
//! [`UsageError`] (exit 2). Hand-written over the arguments, as 07 ▸
//! Dependencies rules: no argument-parsing crate. The arguments arrive as
//! the OS gives them, so one that is not UTF-8 is an error, never a panic.

use std::ffi::OsString;

use ldh_help::Verb;
use ldh_target::Target;

/// What an `ldh` invocation asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Bare `ldh`, or `ldh --help`.
    Primer,
    /// `ldh help <words…> [--json]`, `ldh <verb> --help`, and the aliases
    /// `ldh recipes …` and `ldh schema …`.
    Help {
        words: Vec<String>,
        json: bool,
    },
    Check(CheckArgs),
    /// A verb of 07 that this `ldh` has not built.
    NotBuilt(Verb),
}

/// `ldh check [PATH] [--target T] [--deny-warnings] [--color] [--json] [--]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    pub deny_warnings: bool,
    pub color: bool,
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
    /// A flag that takes a value, last on the line.
    MissingValue {
        verb: Verb,
        flag: String,
    },
    /// An argument that is not UTF-8, as Rust's `Debug` escapes it.
    NotUtf8 {
        arg: String,
    },
    /// `--target` names no target this `ldh` builds.
    UnknownTarget {
        given: String,
    },
}

const HELP_FLAGS: [&str; 2] = ["--help", "-h"];
const VERSION_FLAG: &str = "--version";
const JSON: &str = "--json";
const DENY_WARNINGS: &str = "--deny-warnings";
const COLOR: &str = "--color";
const TARGET: &str = "--target";
/// Everything after it is a positional argument, even if it starts with `-`.
const END_OF_FLAGS: &str = "--";
/// gbcli's top-level aliases of help layers (`gbcli recipes`, `gbcli schema`).
const HELP_ALIASES: [&str; 2] = ["recipes", "schema"];

/// Whether the invocation asks for `--json`, so even an error that stops
/// the parse answers in JSON.
pub fn wants_json(args: &[OsString]) -> bool {
    args.iter()
        .take_while(|a| *a != END_OF_FLAGS)
        .any(|a| a == JSON)
}

/// Parses the arguments after the program name.
pub fn parse(args: &[OsString]) -> Result<Command, UsageError> {
    let args = utf8(args)?;
    let Some((first, rest)) = args.split_first() else {
        return Ok(Command::Primer);
    };
    if HELP_FLAGS.contains(&first.as_str()) && rest.is_empty() {
        return Ok(Command::Primer);
    }
    if HELP_ALIASES.contains(&first.to_lowercase().as_str()) {
        return help(&args, wants_json_str(rest));
    }
    let verb = if first == VERSION_FLAG {
        Verb::Version
    } else {
        Verb::from_name(first).ok_or_else(|| UsageError::UnknownVerb {
            word: first.clone(),
        })?
    };
    if !verb.is_built() {
        return Ok(Command::NotBuilt(verb));
    }
    let json = wants_json_str(rest);
    let flags = rest.iter().take_while(|a| *a != END_OF_FLAGS);
    if verb != Verb::Help && flags.clone().any(|a| HELP_FLAGS.contains(&a.as_str())) {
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

fn utf8(args: &[OsString]) -> Result<Vec<String>, UsageError> {
    args.iter()
        .map(|a| {
            a.to_str()
                .map(str::to_owned)
                .ok_or_else(|| UsageError::NotUtf8 {
                    arg: format!("{a:?}"),
                })
        })
        .collect()
}

fn wants_json_str(rest: &[String]) -> bool {
    rest.iter()
        .take_while(|a| *a != END_OF_FLAGS)
        .any(|a| a == JSON)
}

fn is_flag(arg: &str) -> bool {
    arg.starts_with('-') && arg.len() > 1
}

fn help(rest: &[String], json: bool) -> Result<Command, UsageError> {
    let mut words = Vec::new();
    let mut flags_end = false;
    for arg in rest {
        if !flags_end {
            if arg == END_OF_FLAGS {
                flags_end = true;
                continue;
            }
            if HELP_FLAGS.contains(&arg.as_str()) {
                return Ok(Command::Help {
                    words: vec![Verb::Help.name().to_owned()],
                    json,
                });
            }
            if arg == JSON {
                continue;
            }
            if is_flag(arg) {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Help,
                    flag: arg.clone(),
                });
            }
        }
        words.push(arg.clone());
    }
    Ok(Command::Help { words, json })
}

fn check(rest: &[String]) -> Result<Command, UsageError> {
    let mut out = CheckArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    while let Some(arg) = args.next() {
        let positional = flags_end || !is_flag(arg);
        match arg.as_str() {
            _ if positional => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Check,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            END_OF_FLAGS => flags_end = true,
            JSON => out.json = true,
            DENY_WARNINGS => out.deny_warnings = true,
            COLOR => out.color = true,
            TARGET => {
                let value = args.next().ok_or_else(|| UsageError::MissingValue {
                    verb: Verb::Check,
                    flag: TARGET.to_owned(),
                })?;
                let target = value.parse().map_err(|_| UsageError::UnknownTarget {
                    given: value.clone(),
                })?;
                out.target = Some(target);
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Check,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(Command::Check(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, UsageError> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse(&args)
    }

    fn help(words: &[&str], json: bool) -> Command {
        Command::Help {
            words: words.iter().map(|w| w.to_string()).collect(),
            json,
        }
    }

    fn check(f: impl FnOnce(&mut CheckArgs)) -> Result<Command, UsageError> {
        let mut a = CheckArgs::default();
        f(&mut a);
        Ok(Command::Check(a))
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
    fn recipes_and_schema_alias_their_help_forms_and_version_is_a_verb() {
        assert_eq!(p(&["recipes"]), Ok(help(&["recipes"], false)));
        assert_eq!(
            p(&["recipes", "jump", "--json"]),
            Ok(help(&["recipes", "jump"], true))
        );
        assert_eq!(p(&["schema", "ir"]), Ok(help(&["schema", "ir"], false)));
        assert_eq!(p(&["--version"]), Ok(Command::NotBuilt(Verb::Version)));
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
    fn check_takes_one_path_and_its_flags() {
        assert_eq!(p(&["check"]), check(|_| {}));
        assert_eq!(
            p(&["check", "--deny-warnings", "pong", "--json", "--color"]),
            check(|a| {
                a.path = Some("pong".into());
                a.deny_warnings = true;
                a.json = true;
                a.color = true;
            })
        );
        assert_eq!(
            p(&["check", "--target", "dmg"]),
            check(|a| a.target = Some(Target::Dmg))
        );
    }

    #[test]
    fn after_a_double_dash_every_argument_is_the_path() {
        assert_eq!(
            p(&["check", "--", "-x.ldh"]),
            check(|a| a.path = Some("-x.ldh".into()))
        );
        assert_eq!(
            p(&["check", "--", "--help"]),
            check(|a| a.path = Some("--help".into()))
        );
        assert_eq!(p(&["help", "--", "--json"]), Ok(help(&["--json"], false)));
    }

    #[test]
    fn check_refuses_a_second_path_an_unknown_flag_a_bad_target_and_a_missing_value() {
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
            p(&["check", "--target", "nes"]),
            Err(UsageError::UnknownTarget {
                given: "nes".into()
            })
        );
        assert_eq!(
            p(&["check", "--target"]),
            Err(UsageError::MissingValue {
                verb: Verb::Check,
                flag: "--target".into()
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
            p(&["run", "g.ldh", "--logic-ticks", "9"]),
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

    #[cfg(unix)]
    #[test]
    fn an_argument_that_is_not_utf8_is_a_usage_error() {
        use std::os::unix::ffi::OsStrExt;
        let bad = std::ffi::OsStr::from_bytes(b"\xff.ldh").to_owned();
        assert_eq!(
            parse(&[OsString::from("check"), bad]),
            Err(UsageError::NotUtf8 {
                arg: "\"\\xFF.ldh\"".into()
            })
        );
    }

    #[test]
    fn json_is_wanted_anywhere_before_a_double_dash() {
        let w = |args: &[&str]| wants_json(&args.iter().map(OsString::from).collect::<Vec<_>>());
        assert!(w(&["check", "x", "--json"]));
        assert!(w(&["frob", "--json"]));
        assert!(!w(&["check", "--", "--json"]));
    }
}
