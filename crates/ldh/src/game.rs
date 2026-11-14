//! A game made ready to run: its sources read, checked for the target, and
//! parsed for the interpreter; and the host's side of a run, the key script
//! read from its flags and file, and the wall guard's clock (07 ▸
//! Portability: the core crates have no clock and read no file).

use std::fs;
use std::time::{Duration, Instant};

use gbcli_protocol::{KeyEvent, WallGuardSeconds, parse_keys};
use ldh_check::CheckOptions;
use ldh_help::ErrorCode;
use ldh_interp::{Control, RunError};
use ldh_syntax::Parse;
use ldh_target::Target;

use crate::error::CliError;
use crate::sources;

/// The wall guard's default, as gbcli's (07 ▸ Verbs).
pub const WALL_GUARD_DEFAULT: u64 = 60;

/// A game that checks: its parsed files and the target it was checked for.
pub struct Game {
    pub parses: Vec<Parse>,
    pub target: Target,
}

/// The game at `path`, checked as `ldh check` checks it; one with an error
/// does not run (`check_failed`, exit 4).
pub fn load(path: &str, target: Option<Target>) -> Result<Game, CliError> {
    let sources = sources::load(path)?;
    let options = CheckOptions {
        target,
        deny_warnings: false,
    };
    let report = ldh_check::check_sources(&sources, &options)?;
    let errors: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    if let Some(first) = errors.first() {
        let n = errors.len();
        let s = if n == 1 { "" } else { "s" };
        let p = &first.primary;
        return Err(CliError::new(
            ErrorCode::CheckFailed,
            format!(
                "{path} does not check: {n} error{s}; the first is {}:{}:{}: {}: {}",
                p.file,
                p.line,
                p.col,
                first.code.name(),
                first.message
            ),
            format!("ldh check {path} lists every error; a game runs once it checks"),
        ));
    }
    // check_sources keeps its parses, so the interpreter's are made again.
    let parses = sources
        .iter()
        .map(|s| ldh_syntax::check(&s.name, &s.text))
        .collect();
    Ok(Game {
        parses,
        target: report.target,
    })
}

/// The key events of every `--keys` value, then of `--keys-file`'s text,
/// in gbcli's grammar.
pub fn keys(values: &[String], file: Option<&str>) -> Result<Vec<KeyEvent>, CliError> {
    let mut events = Vec::new();
    for v in values {
        events.extend(parse_keys(v).map_err(key_error)?);
    }
    if let Some(path) = file {
        let text = fs::read_to_string(path).map_err(|e| {
            CliError::new(
                ErrorCode::SourceUnreadable,
                format!("cannot read the key file `{path}`: {e}"),
                "check the --keys-file path; it is named from where ldh runs",
            )
        })?;
        events.extend(parse_keys(&text).map_err(key_error)?);
    }
    Ok(events)
}

fn key_error(e: gbcli_protocol::KeyError) -> CliError {
    CliError::new(
        ErrorCode::BadRequest,
        format!("bad key event `{}`: {}", e.token, e.reason),
        "write [-]BUTTON@TICK tokens, BUTTON one of A B SELECT START RIGHT LEFT UP DOWN \
         and TICK a logic tick from 0: START@30 -START@31",
    )
}

/// The host's clock against the wall guard: asked after every tick.
pub struct WallGuard {
    start: Instant,
    limit: Duration,
    pub seconds: u64,
}

impl WallGuard {
    pub fn new(given: Option<WallGuardSeconds>) -> Self {
        let seconds = given.map_or(WALL_GUARD_DEFAULT, WallGuardSeconds::get);
        WallGuard {
            start: Instant::now(),
            limit: Duration::from_secs(seconds),
            seconds,
        }
    }

    pub fn control(&self) -> Control {
        if self.start.elapsed() > self.limit {
            Control::Stop
        } else {
            Control::Go
        }
    }

    /// The error a run the guard stopped ends with: `ticks` of `of` ran.
    pub fn error(&self, what: &str, ticks: u32, of: Option<u32>) -> CliError {
        let of = of.map_or(String::new(), |n| format!(" of {n}"));
        CliError::new(
            ErrorCode::WallGuard,
            format!(
                "the {what} took more than {} s of host time, stopped after {ticks}{of} logic ticks",
                self.seconds
            ),
            "host time ran out, not a budget of the game's: retry, raise --wall-guard SECONDS \
             (up to 3600), or run fewer --logic-ticks",
        )
    }
}

/// A run's error that is not a debug check, as the CLI error it ends with.
pub fn run_error(e: RunError) -> CliError {
    match e {
        RunError::Limit {
            limit: ldh_interp::Limit::StepBudget,
            ..
        } => CliError::new(
            ErrorCode::BudgetExhausted,
            e.to_string(),
            format!(
                "a loop or emit cycle runs away, or the tick is meant to be this long: \
                 raise --step-budget N (default {})",
                ldh_interp::STEPS_PER_TICK
            ),
        ),
        RunError::UnknownScene { .. } => CliError::new(
            ErrorCode::BadRequest,
            e.to_string(),
            "pass one of them to --scene, or leave it out to start in the game's start scene",
        ),
        _ => CliError::new(
            ErrorCode::Unsupported,
            e.to_string(),
            "ldh check accepts it, but the interpreter cannot run it yet; \
             run a game without it",
        ),
    }
}
