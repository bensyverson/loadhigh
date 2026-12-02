//! The library behind the `ldh` executable: argument parsing, reading the
//! files a PATH means, and each built verb's run and rendering, so
//! `main.rs` only prints what [`run`] returns (07 ▸ Rust workspace: a
//! library and a thin executable). A host crate: it reads files; the core
//! crates it calls do not, and they hold the decisions.
//!
//! Every error ends as a [`error::CliError`]: its two lines on stderr and,
//! with `--json`, also the envelope on stdout (gbcli prints an op's error
//! the same way).

pub mod args;
pub mod args_interp;
pub mod budget;
mod budget_canvas;
mod budget_overrun;
mod budget_tiles;
pub mod build;
pub mod build_banks;
mod build_rom0;
mod build_warnings;
pub mod check;
pub mod check_build;
mod check_fonts;
mod check_strips;
pub mod envelope;
pub mod error;
pub mod fix;
pub mod fmt;
pub mod game;
pub mod ir;
pub mod lint;
pub mod live;
pub mod measure;
pub mod play;
pub mod rev;
mod rom_shot;
mod shade_listing;
pub mod shot;
pub mod sources;
pub mod test_rom;
pub mod test_rom_lines;
pub mod test_rom_look;
mod test_rom_reads;
pub mod test_verb;
pub mod version;
mod window;

use std::ffi::OsString;

use ldh_check::CheckOptions;
use ldh_diag::text::Color;
use ldh_help::ExitCode;

use crate::args::{CheckArgs, Command};
use crate::error::CliError;

/// What one invocation prints and how it exits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit: ExitCode,
}

/// Runs `ldh` on the arguments after the program name, as the OS gave them.
pub fn run(args: &[OsString]) -> Output {
    let json = args::wants_json(args);
    let result = match args::parse(args) {
        Ok(Command::Primer) => Ok(Output::stdout(ldh_help::primer(), ExitCode::Success)),
        Ok(Command::Help { words, json }) => help(&words, json),
        Ok(Command::Version { json }) => Ok(version::version_verb(json)),
        Ok(Command::Check(a)) => check_verb(&a),
        Ok(Command::Run(a)) if a.on == args_interp::On::Rom => rom_shot::run_on_rom(&a),
        Ok(Command::Run(a)) => play::run_verb(&a),
        Ok(Command::Trace(a)) => play::trace_verb(&a),
        Ok(Command::Play(a)) => window::play_verb(&a),
        Ok(Command::Test(a)) => test_verb::test_verb(&a),
        Ok(Command::Ir(a)) => ir::ir_verb(&a),
        Ok(Command::Build(a)) => build::build_verb(&a),
        Ok(Command::Measure(a)) => measure::measure_verb(&a),
        Ok(Command::Budget(a)) => budget::budget_verb(&a),
        Ok(Command::Fmt(a)) => fmt::fmt_verb(&a),
        Ok(Command::Fix(a)) => fix::fix_verb(&a),
        Ok(Command::Lint(a)) => lint::lint_verb(&a),
        Ok(Command::NotBuilt(verb)) => Err(CliError::not_built(verb)),
        Err(e) => Err(e.into()),
    };
    result.unwrap_or_else(|e| Output::error(&e, json))
}

/// `ldh help`: a page on stdout, or with `--json` the page enveloped.
fn help(words: &[String], json: bool) -> Result<Output, CliError> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let page = ldh_help::help(&words)?;
    let text = if json {
        envelope::ok(&page)
    } else {
        page.text()
    };
    Ok(Output::stdout(text, ExitCode::Success))
}

fn check_verb(a: &CheckArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let sources = sources::load_with_siblings(path)?;
    let options = CheckOptions {
        target: a.target,
        deny_warnings: a.deny_warnings,
    };
    let parsed = game::parse(&sources, &options)?;
    let ldh_check::GameCheck {
        mut report,
        checked,
    } = ldh_interp::check_parsed(&parsed, &sources);
    check_strips::add_strip_sizes(path, &sources, a.target, &mut report)?;
    check_fonts::add_missing_glyphs(path, &sources, a.target, &mut report)?;
    check_build::add_build_refusal(
        path,
        a.target,
        &sources,
        &parsed,
        checked.as_ref(),
        a.deny_warnings,
        &mut report,
    )?;
    let files = check::revs(&sources);
    let color = if a.color { Color::Always } else { Color::Never };
    let text = if a.json {
        check::json(&report, &files)
    } else {
        check::text(&report, &files, color)
    };
    Ok(Output::stdout(text, check::exit_code(&report)))
}

impl Output {
    fn stdout(stdout: String, exit: ExitCode) -> Output {
        Output {
            stdout,
            stderr: String::new(),
            exit,
        }
    }

    /// The error's two lines on stderr; with `--json`, the envelope too.
    fn error(e: &CliError, json: bool) -> Output {
        Output {
            stdout: if json {
                envelope::error(e)
            } else {
                String::new()
            },
            stderr: e.text(),
            exit: e.exit_code(),
        }
    }
}
