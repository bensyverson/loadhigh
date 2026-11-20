//! `ldh fmt` and `ldh fmt --check` (07 ▸ Verbs; 08 ▸ `ldh fmt`): each file
//! of the game in ldh-fmt's canonical form. Which form, and which files it
//! refuses, is ldh-fmt's; this module reads the files, writes the changed
//! ones back and prints what changed.

use std::fs;

use ldh_diag::Diagnostic;
use ldh_diag::json::JsonReport;
use ldh_diag::text::{Color, render_all};
use ldh_fmt::FmtError;
use ldh_help::{ErrorCode, ExitCode, Verb};
use serde::Serialize;

use crate::args::UsageError;
use crate::error::CliError;
use crate::{Output, envelope, sources};

/// `ldh fmt [PATH] [--check] [--json] [--]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FmtArgs {
    pub path: Option<String>,
    pub check: bool,
    pub json: bool,
}

const CHECK: &str = "--check";

/// Parses `ldh fmt`'s arguments.
pub fn parse(rest: &[String]) -> Result<FmtArgs, UsageError> {
    let mut out = FmtArgs::default();
    let mut flags_end = false;
    for arg in rest {
        let positional = flags_end || !(arg.starts_with('-') && arg.len() > 1);
        match arg.as_str() {
            _ if positional => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Fmt,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            CHECK => out.check = true,
            flag if Verb::Fmt.flags_not_built().contains(&flag) => {
                return Err(UsageError::FlagNotBuilt {
                    verb: Verb::Fmt,
                    flag: arg.clone(),
                });
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Fmt,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct FmtResult<'a> {
    check: bool,
    /// The files fmt changed, or with `--check` would change.
    changed: &'a [String],
    #[serde(flatten)]
    report: JsonReport<'a>,
}

pub fn fmt_verb(a: &FmtArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let files = sources::load(path)?;
    let mut changed: Vec<(String, String)> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for f in &files {
        match ldh_fmt::format(&f.name, &f.text) {
            Ok(text) if text != f.text => changed.push((f.name.clone(), text)),
            Ok(_) => {}
            Err(FmtError::Diagnostics(mut d)) => diagnostics.append(&mut d),
            // Before any file is written: a formatter defect leaves the game
            // as it was.
            Err(FmtError::Internal(why)) => {
                return Err(CliError::new(
                    ErrorCode::Unsupported,
                    format!("ldh fmt cannot format {}: {why}", f.name),
                    "a formatter defect: nothing was written; report it with the file",
                ));
            }
        }
    }
    if !a.check {
        for (name, text) in &changed {
            fs::write(name, text).map_err(|e| {
                CliError::new(
                    ErrorCode::IoFailed,
                    format!("{name} could not be written: {e}"),
                    "check that the file is writable",
                )
            })?;
        }
    }
    let names: Vec<String> = changed.into_iter().map(|(n, _)| n).collect();
    let failed = !diagnostics.is_empty() || (a.check && !names.is_empty());
    let exit = if failed {
        ExitCode::No
    } else {
        ExitCode::Success
    };
    let text = if a.json {
        envelope::ok(&FmtResult {
            check: a.check,
            changed: &names,
            report: JsonReport::new(&diagnostics),
        })
    } else {
        let mut out = render_all(&diagnostics, Color::Never);
        for n in &names {
            out.push_str(n);
            out.push('\n');
        }
        out
    };
    Ok(Output::stdout(text, exit))
}
