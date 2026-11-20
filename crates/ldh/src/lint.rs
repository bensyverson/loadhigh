//! `ldh lint` (07 ▸ Verbs; 08 ▸ Lint catalog): what ldh-lint found, as
//! text or as the `--json` envelope's result, with each file's rev. Which
//! lints run, which count as errors and what a refused game reports are
//! ldh-lint's; this module parses the flags and prints.

use ldh_diag::Code;
use ldh_diag::json::JsonReport;
use ldh_diag::text::{Color, render_all};
use ldh_help::{ExitCode, Verb};
use ldh_lint::{LintOptions, lint_sources};
use ldh_target::Target;
use serde::Serialize;

use crate::args::UsageError;
use crate::check::{FileRev, revs};
use crate::error::CliError;
use crate::{Output, envelope, sources};

/// `ldh lint [PATH] [--only CODE]… [--deny CODE]… [--target T] [--json] [--]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintArgs {
    pub path: Option<String>,
    pub options: LintOptions,
    pub target: Option<Target>,
    pub json: bool,
}

const ONLY: &str = "--only";
const DENY: &str = "--deny";
const TARGET: &str = "--target";

/// The lint `value` names, or why it is no lint.
fn lint_code(flag: &str, value: &str) -> Result<Code, UsageError> {
    match Code::from_name(value) {
        Some(code) if ldh_lint::is_lint(code) => Ok(code),
        Some(_) => Err(UsageError::BadValue {
            flag: flag.to_owned(),
            message: format!("{flag} takes a lint's code (L-…), and {value} is not a lint"),
        }),
        None => Err(UsageError::BadValue {
            flag: flag.to_owned(),
            message: format!(
                "{flag} takes a lint's code, and {value} is no code: ldh help codes lists them"
            ),
        }),
    }
}

/// Parses `ldh lint`'s arguments.
pub fn parse(rest: &[String]) -> Result<LintArgs, UsageError> {
    let mut out = LintArgs::default();
    let mut flags_end = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        let positional = flags_end || !(arg.starts_with('-') && arg.len() > 1);
        let mut value = |flag: &str| {
            args.next().ok_or_else(|| UsageError::MissingValue {
                verb: Verb::Lint,
                flag: flag.to_owned(),
            })
        };
        match arg.as_str() {
            _ if positional => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Lint,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            ONLY => {
                let code = lint_code(ONLY, value(ONLY)?)?;
                out.options.only.push(code);
            }
            DENY => {
                let code = lint_code(DENY, value(DENY)?)?;
                out.options.deny.push(code);
            }
            TARGET => {
                let v = value(TARGET)?;
                out.target = Some(
                    v.parse()
                        .map_err(|_| UsageError::UnknownTarget { given: v.clone() })?,
                );
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Lint,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct JsonLint<'a> {
    target: &'a str,
    files: &'a [FileRev],
    #[serde(flatten)]
    report: JsonReport<'a>,
}

pub fn lint_verb(a: &LintArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let files = sources::load(path)?;
    let report = lint_sources(&files, a.target, &a.options)?;
    let revs = revs(&files);
    let exit = if report.has_findings() {
        ExitCode::No
    } else {
        ExitCode::Success
    };
    let text = if a.json {
        envelope::ok(&JsonLint {
            target: report.target.name(),
            files: &revs,
            report: JsonReport::new(&report.diagnostics),
        })
    } else {
        let mut out = render_all(&report.diagnostics, Color::Never);
        for f in &revs {
            out.push_str(&format!("rev {} {}\n", f.file, f.rev));
        }
        out
    };
    Ok(Output::stdout(text, exit))
}
