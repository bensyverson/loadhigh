//! `ldh fmt` and `ldh fmt --check` (07 ▸ Verbs; 08 ▸ `ldh fmt`): each file
//! of the game in ldh-fmt's canonical form. Which form, and which files it
//! refuses, is ldh-fmt's; this module reads the files, writes the changed
//! ones back (all or none, each replaced by a rename) and prints what
//! changed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

/// What the CLI says when a refused file kept every file as it was.
const NOTHING_WRITTEN: &str = "nothing was written: ldh fmt rewrites a game's files only when it \
                               can format every one";

/// A file's canonical text, written beside it under a temporary name and
/// waiting to replace it ([`commit`]).
#[derive(Debug)]
pub struct Staged {
    /// The file's name as `ldh` prints it.
    name: String,
    /// The file to replace: the name with every link followed, so a link
    /// stays a link and its target is rewritten.
    target: PathBuf,
    temp: PathBuf,
}

/// Writes each changed file's text beside it under a temporary name, with
/// the original's permissions, and checks that every original can be
/// written. On a failure no original has been touched, and the temporary
/// files written so far are removed.
pub fn stage(changed: &[(String, String)]) -> Result<Vec<Staged>, CliError> {
    let mut staged: Vec<Staged> = Vec::new();
    for (name, text) in changed {
        match stage_one(name, text) {
            Ok(s) => staged.push(s),
            Err(e) => {
                discard(&staged);
                return Err(write_failed(name, &e, &[]));
            }
        }
    }
    Ok(staged)
}

fn stage_one(name: &str, text: &str) -> io::Result<Staged> {
    let target = fs::canonicalize(name)?;
    // Renaming replaces a file whatever its own permissions; a file its
    // owner made read-only is refused, as writing it in place would be.
    let original = fs::OpenOptions::new().write(true).open(&target)?;
    let permissions = original.metadata()?.permissions();
    drop(original);
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = target.with_file_name(format!(".{file_name}.ldh-fmt-{}", std::process::id()));
    let written = fs::write(&temp, text).and_then(|()| fs::set_permissions(&temp, permissions));
    if let Err(e) = written {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    Ok(Staged {
        name: name.to_owned(),
        target,
        temp,
    })
}

/// Replaces each staged file's original by renaming its temporary file
/// over it (`rename` is [`fs::rename`] but in tests). A failure partway
/// removes the temporary files left and names the files already
/// rewritten.
pub fn commit(
    staged: Vec<Staged>,
    mut rename: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), CliError> {
    let mut done: Vec<String> = Vec::new();
    for (i, s) in staged.iter().enumerate() {
        if let Err(e) = rename(&s.temp, &s.target) {
            discard(&staged[i..]);
            return Err(write_failed(&s.name, &e, &done));
        }
        done.push(s.name.clone());
    }
    Ok(())
}

fn discard(staged: &[Staged]) {
    for s in staged {
        let _ = fs::remove_file(&s.temp);
    }
}

fn write_failed(name: &str, e: &io::Error, done: &[String]) -> CliError {
    let written = if done.is_empty() {
        "nothing was written".to_owned()
    } else {
        format!("already rewritten: {}", done.join(", "))
    };
    CliError::new(
        ErrorCode::IoFailed,
        format!("{name} could not be written: {e}; {written}"),
        "check that the file and its folder are writable",
    )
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
    // All or nothing (Revision 1120): a refused file keeps every file as
    // it was.
    let refused = !diagnostics.is_empty();
    let mut warnings: Vec<String> = Vec::new();
    if !a.check {
        if refused {
            changed.clear();
            warnings.push(NOTHING_WRITTEN.to_owned());
        } else {
            commit(stage(&changed)?, |from, to| fs::rename(from, to))?;
        }
    }
    let names: Vec<String> = changed.iter().map(|(n, _)| n.clone()).collect();
    let failed = refused || (a.check && !names.is_empty());
    let exit = if failed {
        ExitCode::No
    } else {
        ExitCode::Success
    };
    let result = FmtResult {
        check: a.check,
        changed: &names,
        report: JsonReport::new(&diagnostics),
    };
    if a.json {
        return Ok(Output::stdout(
            envelope::ok_warning(&result, &warnings),
            exit,
        ));
    }
    let mut out = render_all(&diagnostics, Color::Never);
    for (n, formatted) in &changed {
        if a.check {
            let before = files
                .iter()
                .find(|f| &f.name == n)
                .expect("a changed file came from the loaded sources");
            out.push_str(&first_difference(n, &before.text, formatted));
        } else {
            out.push_str(n);
            out.push('\n');
        }
    }
    let mut stderr = String::new();
    for w in &warnings {
        stderr.push_str(&format!("ldh: {w}\n"));
    }
    Ok(Output {
        stdout: out,
        stderr,
        exit,
    })
}

/// The first line that differs, with its old and new text escaped so that
/// indentation and a missing final newline are visible.
fn first_difference(name: &str, before: &str, after: &str) -> String {
    let mut at = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(at) {
        at -= 1;
    }
    let line = before[..at].matches('\n').count() + 1;
    let tail = before[..at]
        .rsplit_once('\n')
        .map_or(&before[..at], |(_, tail)| tail);
    let column = tail.chars().count() + 1;
    fn line_at(text: &str, at: usize) -> &str {
        let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let to = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        &text[from..to]
    }
    format!(
        "{name}:{line}:{column}: first difference\n- {:?}\n+ {:?}\n",
        line_at(before, at),
        line_at(after, at)
    )
}
