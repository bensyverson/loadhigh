//! The command line, parsed: argv to a typed [`Command`] or a
//! [`UsageError`] (exit 2). Hand-written over the arguments, as 07 ▸
//! Dependencies rules: no argument-parsing crate. The arguments arrive as
//! the OS gives them, so one that is not UTF-8 is an error, never a panic.

use std::ffi::OsString;

use ldh_help::Verb;
use ldh_target::Target;

pub use crate::args_interp::{LiveArgs, PlayArgs, TestArgs};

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
    /// `ldh version [--json]`, and its alias `ldh --version`.
    Version {
        json: bool,
    },
    Check(CheckArgs),
    Run(PlayArgs),
    Trace(PlayArgs),
    /// `ldh play`: the game in a window.
    Play(LiveArgs),
    Test(TestArgs),
    Ir(IrArgs),
    Build(crate::build::BuildArgs),
    Measure(crate::measure::MeasureArgs),
    Budget(crate::budget::BudgetArgs),
    Fmt(crate::fmt::FmtArgs),
    Fix(crate::fix::FixArgs),
    Lint(crate::lint::LintArgs),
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

/// `ldh ir [PATH] [--target T] [--passes LIST] [--json] [--]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IrArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    pub passes: ldh_opt::Passes,
    pub json: bool,
}

/// `--passes`: the optimization passes to run over LIR (ldh-opt), `all`
/// (the default), `none`, or names joined by commas.
pub(crate) const PASSES: &str = "--passes";

/// `--passes`'s value, read.
pub(crate) fn passes(given: &str) -> Result<ldh_opt::Passes, UsageError> {
    ldh_opt::Passes::parse(given).map_err(|message| UsageError::BadValue {
        flag: PASSES.into(),
        message,
    })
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
    /// A positional argument to a verb that takes none.
    NoArgument {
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
    /// A flag 07 designs that this `ldh` has not built (`test --on rom`).
    FlagNotBuilt {
        verb: Verb,
        flag: String,
    },
    /// A flag's value is not one it takes; `message` says why.
    BadValue {
        flag: String,
        message: String,
    },
    /// `ldh trace` without `--logic-ticks`: a trace has no default length.
    NeedsLogicTicks {
        path: String,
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
        Verb::Version => version(rest, json),
        Verb::Check => check(rest),
        Verb::Run => crate::args_interp::play(verb, rest).map(Command::Run),
        Verb::Trace => crate::args_interp::play(verb, rest).map(Command::Trace),
        Verb::Play => crate::args_interp::live(rest).map(Command::Play),
        Verb::Test => crate::args_interp::test(rest).map(Command::Test),
        Verb::Ir => ir(rest),
        Verb::Build => crate::build::parse(rest).map(Command::Build),
        Verb::Measure => crate::measure::parse(rest).map(Command::Measure),
        Verb::Budget => crate::budget::parse(rest).map(Command::Budget),
        Verb::Fmt => crate::fmt::parse(rest).map(Command::Fmt),
        Verb::Fix => crate::fix::parse(rest).map(Command::Fix),
        Verb::Lint => crate::lint::parse(rest).map(Command::Lint),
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

fn version(rest: &[String], json: bool) -> Result<Command, UsageError> {
    let mut flags_end = false;
    for arg in rest {
        match arg.as_str() {
            _ if flags_end || !is_flag(arg) => {
                return Err(UsageError::NoArgument {
                    verb: Verb::Version,
                    arg: arg.clone(),
                });
            }
            END_OF_FLAGS => flags_end = true,
            JSON => {}
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Version,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(Command::Version { json })
}

fn ir(rest: &[String]) -> Result<Command, UsageError> {
    let mut out = IrArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    while let Some(arg) = args.next() {
        let positional = flags_end || !is_flag(arg);
        match arg.as_str() {
            _ if positional => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Ir,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            END_OF_FLAGS => flags_end = true,
            JSON => out.json = true,
            TARGET => {
                let value = args.next().ok_or_else(|| UsageError::MissingValue {
                    verb: Verb::Ir,
                    flag: TARGET.to_owned(),
                })?;
                let target = value.parse().map_err(|_| UsageError::UnknownTarget {
                    given: value.clone(),
                })?;
                out.target = Some(target);
            }
            PASSES => {
                let value = args.next().ok_or_else(|| UsageError::MissingValue {
                    verb: Verb::Ir,
                    flag: PASSES.to_owned(),
                })?;
                out.passes = passes(value)?;
            }
            flag if Verb::Ir.flags_not_built().contains(&flag) => {
                return Err(UsageError::FlagNotBuilt {
                    verb: Verb::Ir,
                    flag: arg.clone(),
                });
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Ir,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(Command::Ir(out))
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
