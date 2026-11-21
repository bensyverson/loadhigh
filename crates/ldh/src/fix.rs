//! `ldh fix` (07 ▸ Verbs; 08 ▸ `ldh fix`): which edits to make, and which
//! to refuse, is ldh-fix's; this module parses the flags, holds each file
//! to its `--rev`, writes the changed files back (all or none, each
//! replaced by a rename, as `ldh fmt` does) and prints the report.

use ldh_diag::{Code, Fixability};
use ldh_fix::{Change, FixOptions, FixReport, Skipped};
use ldh_help::{ErrorCode, ExitCode, Verb};
use ldh_target::Target;
use serde::Serialize;

use crate::args::UsageError;
use crate::check::FileRev;
use crate::error::CliError;
use crate::rev::rev;
use crate::{Output, envelope, fmt, sources};

/// `ldh fix [PATH] [--only CODE]… [--all] [--dry-run] [--rev [FILE=]h-…]…
/// [--target T] [--json] [--]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixArgs {
    pub path: Option<String>,
    pub options: FixOptions,
    pub dry_run: bool,
    pub revs: Vec<RevArg>,
    pub json: bool,
}

/// One `--rev`: the file it guards, unnamed when PATH is one file, and the
/// rev that file must still have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevArg {
    pub file: Option<String>,
    pub rev: String,
}

const ONLY: &str = "--only";
const REV: &str = "--rev";
const TARGET: &str = "--target";

/// The code `value` names, if it is one whose diagnostics carry edits.
fn fix_code(value: &str) -> Result<Code, UsageError> {
    let bad = |message: String| UsageError::BadValue {
        flag: ONLY.to_owned(),
        message,
    };
    match Code::from_name(value) {
        None => Err(bad(format!(
            "{ONLY} takes a code, and {value} is no code: ldh help codes lists them"
        ))),
        Some(code) if code.fixability() == Fixability::Never => Err(bad(format!(
            "{value} carries no fix or suggestion, so {ONLY} {value} would apply nothing: \
             ldh help {value} says what to do instead"
        ))),
        Some(code) => Ok(code),
    }
}

/// A `--rev` value: `h-` and 16 hex digits, after `FILE=` when it names
/// its file.
fn rev_arg(value: &str) -> Result<RevArg, UsageError> {
    let (file, rev) = match value.rsplit_once('=') {
        Some((file, rev)) => (Some(file.to_owned()), rev),
        None => (None, value),
    };
    let hex = rev.strip_prefix("h-").unwrap_or("");
    if hex.len() != 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(UsageError::BadValue {
            flag: REV.to_owned(),
            message: format!(
                "{REV} takes a file's rev as ldh check prints it, h- and 16 hex digits, \
                 after FILE= in a game of several files; {value} is not one"
            ),
        });
    }
    Ok(RevArg {
        file,
        rev: rev.to_owned(),
    })
}

/// Parses `ldh fix`'s arguments.
pub fn parse(rest: &[String]) -> Result<FixArgs, UsageError> {
    let mut out = FixArgs::default();
    let mut flags_end = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        let positional = flags_end || !(arg.starts_with('-') && arg.len() > 1);
        let mut value = |flag: &str| {
            args.next().ok_or_else(|| UsageError::MissingValue {
                verb: Verb::Fix,
                flag: flag.to_owned(),
            })
        };
        match arg.as_str() {
            _ if positional => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Fix,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            "--all" => out.options.all = true,
            "--dry-run" => out.dry_run = true,
            ONLY => {
                let code = fix_code(value(ONLY)?)?;
                out.options.only.push(code);
            }
            REV => out.revs.push(rev_arg(value(REV)?)?),
            TARGET => {
                let v = value(TARGET)?;
                let target: Target = v
                    .parse()
                    .map_err(|_| UsageError::UnknownTarget { given: v.clone() })?;
                out.options.target = Some(target);
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Fix,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

/// Each `--rev` held to its file as read: a file changed since is
/// `rev_mismatch` (exit 3); a rev that names no file of the game is a
/// usage error.
fn hold_revs(revs: &[RevArg], files: &[ldh_check::SourceFile]) -> Result<(), CliError> {
    for r in revs {
        let file = match &r.file {
            Some(name) => {
                files
                    .iter()
                    .find(|f| &f.name == name)
                    .ok_or_else(|| UsageError::BadValue {
                        flag: REV.to_owned(),
                        message: format!(
                            "{REV} {name}={} names no file of the game; name it as ldh check \
                         prints it",
                            r.rev
                        ),
                    })?
            }
            None => match files {
                [one] => one,
                _ => {
                    return Err(UsageError::BadValue {
                        flag: REV.to_owned(),
                        message: format!(
                            "{REV} {} names no file, and the game has {} files: write \
                             {REV} FILE={}",
                            r.rev,
                            files.len(),
                            r.rev
                        ),
                    }
                    .into());
                }
            },
        };
        let now = rev(file.text.as_bytes());
        if now != r.rev {
            return Err(CliError::new(
                ErrorCode::RevMismatch,
                format!(
                    "{} changed since {REV} {}: it is now {now}; nothing was written",
                    file.name, r.rev
                ),
                "read the file again (ldh check prints each file's rev) and run ldh fix \
                 with its new rev",
            ));
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct JsonFix<'a> {
    target: &'a str,
    dry_run: bool,
    applied: &'a [Change],
    skipped: &'a [Skipped],
    suggestions_left: usize,
    /// The files fix changed, or with `--dry-run` would change.
    changed: Vec<&'a str>,
    /// Every file's rev after the fixes (as it is, under `--dry-run`).
    files: Vec<FileRev>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
}

pub fn fix_verb(a: &FixArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let files = sources::load(path)?;
    hold_revs(&a.revs, &files)?;
    let report = ldh_fix::fix(&files, &a.options)?;
    let changed: Vec<(String, String)> = report
        .changed()
        .map(|f| (f.name.clone(), f.after.clone()))
        .collect();
    if !a.dry_run {
        fmt::commit(fmt::stage(&changed)?, |from, to| std::fs::rename(from, to))?;
    }
    let text = if a.json {
        json(&report, a.dry_run)
    } else {
        text(&report, &changed, a.dry_run)
    };
    Ok(Output::stdout(text, ExitCode::Success))
}

fn text(report: &FixReport, changed: &[(String, String)], dry_run: bool) -> String {
    let mut out = report.text();
    if dry_run {
        out.push_str(&report.diff());
    } else {
        for (name, after) in changed {
            out.push_str(&format!("rev {name} {}\n", rev(after.as_bytes())));
        }
    }
    out
}

fn json(report: &FixReport, dry_run: bool) -> String {
    let files = report
        .files
        .iter()
        .map(|f| FileRev {
            file: f.name.clone(),
            rev: rev(if dry_run { &f.before } else { &f.after }.as_bytes()),
        })
        .collect();
    envelope::ok(&JsonFix {
        target: report.target.name(),
        dry_run,
        applied: &report.applied,
        skipped: &report.skipped,
        suggestions_left: report.suggestions_left,
        changed: report.changed().map(|f| f.name.as_str()).collect(),
        files,
        diff: dry_run.then(|| report.diff()),
    })
}
