//! `ldh build [PATH] [--out FILE.gb] [--target T] [--json] [--]` (07 ▸
//! Verbs, the Act row): the game checked, lowered by ldh-lower, emitted by
//! ldh-gb and built by gbcli's `build` op (ldh-gbcli), writing the ROM, the
//! `.sym` beside it as gbcli's `--out FILE` does, and the layout map the
//! oracle reads, `FILE.layout.json`. A link error names a section, which
//! ldh-gb names `file:line:owner`, so it is reported at that `.ldh` line.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ldh_gbcli::{BuildError, HarnessError};
use ldh_help::{ErrorCode, ExitCode, Verb};
use serde::Serialize;

use crate::args::UsageError;
use crate::error::CliError;
use crate::{Output, envelope, game};

/// `ldh build`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildArgs {
    pub path: Option<String>,
    pub out: Option<String>,
    pub target: Option<ldh_target::Target>,
    pub json: bool,
}

pub fn parse(rest: &[String]) -> Result<BuildArgs, UsageError> {
    let mut out = BuildArgs::default();
    let mut args = rest.iter();
    let mut flags_end = false;
    let value = |args: &mut std::slice::Iter<'_, String>, flag: &str| {
        args.next()
            .cloned()
            .ok_or_else(|| UsageError::MissingValue {
                verb: Verb::Build,
                flag: flag.to_owned(),
            })
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            _ if flags_end || !arg.starts_with('-') || arg == "-" => {
                if out.path.is_some() {
                    return Err(UsageError::ExtraArgument {
                        verb: Verb::Build,
                        arg: arg.clone(),
                    });
                }
                out.path = Some(arg.clone());
            }
            "--" => flags_end = true,
            "--json" => out.json = true,
            "--out" => out.out = Some(value(&mut args, "--out")?),
            "--target" => {
                let given = value(&mut args, "--target")?;
                out.target = Some(
                    given
                        .parse()
                        .map_err(|_| UsageError::UnknownTarget { given })?,
                );
            }
            _ => {
                return Err(UsageError::UnknownFlag {
                    verb: Verb::Build,
                    flag: arg.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct Built<'a> {
    target: &'a str,
    rom: String,
    sym: String,
    layout: String,
}

/// The gbcli `ldh` builds with: `LDH_GBCLI`, else `gbcli` on PATH.
fn gbcli() -> PathBuf {
    std::env::var_os("LDH_GBCLI").map_or_else(|| PathBuf::from("gbcli"), PathBuf::from)
}

/// The ROM's default path: `build/<name>.gb` in the game's folder.
fn default_out(path: &str) -> PathBuf {
    let p = Path::new(path);
    let name = if p.is_dir() {
        std::path::absolute(p)
            .ok()
            .and_then(|a| a.file_name().map(|n| n.to_string_lossy().into_owned()))
    } else {
        p.file_stem().map(|n| n.to_string_lossy().into_owned())
    };
    crate::shot::root(path)
        .join("build")
        .join(format!("{}.gb", name.unwrap_or_else(|| "game".to_owned())))
}

pub fn build_verb(a: &BuildArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let g = game::load(path, a.target)?;
    let checked = ldh_check::check(&g.parses);
    let lir = ldh_lower::lower(&checked).map_err(|e| crate::ir::lower_error(path, e))?;
    let asm = ldh_gb::emit(&lir).map_err(|e| {
        CliError::new(
            ErrorCode::Unsupported,
            e.to_string(),
            format!(
                "ldh run {path} runs it on the interpreter, which the backend is catching up to"
            ),
        )
    })?;
    let rom = a
        .out
        .as_ref()
        .map_or_else(|| default_out(path), PathBuf::from);
    let rom = std::path::absolute(&rom).unwrap_or(rom);
    if let Some(dir) = rom.parent() {
        std::fs::create_dir_all(dir).map_err(|e| io_error(dir, &e))?;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-build-{}-{nanos}", std::process::id()));
    let made = ldh_gbcli::build_asm(&gbcli(), &work, &asm, &rom);
    let _ = std::fs::remove_dir_all(&work);
    made.map_err(build_error)?;
    let layout = rom.with_extension("layout.json");
    std::fs::write(&layout, ldh_lower::layout_map(&lir).to_json())
        .map_err(|e| io_error(&layout, &e))?;
    let built = Built {
        target: g.target.name(),
        rom: a.out.clone().unwrap_or_else(|| rom.display().to_string()),
        sym: sibling(a.out.as_deref(), &rom, "sym"),
        layout: sibling(a.out.as_deref(), &rom, "layout.json"),
    };
    let text = if a.json {
        envelope::ok(&built)
    } else {
        format!(
            "built {}\n  symbols {}\n  layout  {}\n",
            built.rom, built.sym, built.layout
        )
    };
    Ok(Output::stdout(text, ExitCode::Success))
}

/// A file beside the ROM, spelled as `--out` spelled the ROM.
fn sibling(given: Option<&str>, rom: &Path, ext: &str) -> String {
    given
        .map_or_else(|| rom.to_owned(), PathBuf::from)
        .with_extension(ext)
        .display()
        .to_string()
}

fn io_error(p: &Path, e: &std::io::Error) -> CliError {
    CliError::new(
        ErrorCode::IoFailed,
        format!("cannot write `{}`: {e}", p.display()),
        "choose a folder ldh can write with --out",
    )
}

/// gbcli's refusal, verbatim, at the `.ldh` line its section names.
fn build_error(e: BuildError) -> CliError {
    let h = match e {
        BuildError::Io(why) => {
            return CliError::new(ErrorCode::IoFailed, why, "check the temporary folder");
        }
        BuildError::Harness(h) => h,
    };
    match h {
        HarnessError::Gbcli { error, .. }
            if error.code == gbcli_protocol::ErrorCode::ToolchainMissing =>
        {
            CliError::new(ErrorCode::ToolchainMissing, error.message, error.remedy)
        }
        HarnessError::Gbcli { error, .. } => {
            let at = ldh_gb::section_source(&error.message)
                .map(|s| format!("{}:{}: in {}: ", s.file, s.line, s.owner))
                .unwrap_or_default();
            CliError::new(
                ErrorCode::BuildFailed,
                format!("{at}gbcli could not build the ROM: {}", error.message),
                "a compiler defect: report it with the game that shows it",
            )
        }
        other => CliError::new(
            ErrorCode::ToolchainMissing,
            format!("ldh build builds with gbcli: {other}"),
            "LDH_GBCLI names the binary, else gbcli on PATH",
        ),
    }
}
