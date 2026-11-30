//! A game made ready to run: its sources read and parsed once, then
//! checked once for the target; and the host's side of a run, the key script
//! read from its flags and file, and the wall guard's clock (07 ▸
//! Portability: the core crates have no clock and read no file).

use std::fs;
use std::time::{Duration, Instant};

use gbcli_protocol::{KeyEvent, WallGuardSeconds, parse_keys};
use ldh_check::{CheckOptions, Checked, GameCheck, ParsedGame, SourceFile};
use ldh_help::ErrorCode;
use ldh_interp::{Control, RunError, SavProblem};
use ldh_target::Target;

use crate::error::CliError;
use crate::sources;

/// The wall guard's default, as gbcli's (07 ▸ Verbs).
pub const WALL_GUARD_DEFAULT: u64 = 60;

/// A game's sources parsed once, with the target they are checked for;
/// [`check`] checks them once.
pub type Game = ParsedGame;

/// The game at `path`, its sources read and parsed, and its target settled
/// from its manifest and `target` (07 ▸ Verbs ▸ `--target T`).
pub fn load(path: &str, target: Option<Target>) -> Result<Game, CliError> {
    load_inner(path, target, false)
}

/// The game at `path`, with a file's sibling sources included as `ldh check`
/// reads them.
pub fn load_with_siblings(path: &str, target: Option<Target>) -> Result<Game, CliError> {
    load_inner(path, target, true)
}

fn load_inner(path: &str, target: Option<Target>, siblings: bool) -> Result<Game, CliError> {
    let sources = if siblings {
        sources::load_with_siblings(path)?
    } else {
        sources::load(path)?
    };
    let options = CheckOptions {
        target,
        deny_warnings: false,
    };
    parse(&sources, &options)
}

/// `sources` parsed as one game under `options`.
pub fn parse(sources: &[SourceFile], options: &CheckOptions) -> Result<Game, CliError> {
    Ok(ldh_check::parse_game(sources, options)?)
}

/// Game `g`, loaded from `path`, checked as `ldh check` checks it: one
/// with an error does not run or build (`check_failed`, exit 4).
pub fn check<'a>(path: &str, g: &'a Game) -> Result<Checked<'a>, CliError> {
    let GameCheck { report, checked } = g.check();
    let errors: Vec<_> = report
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    if !errors.is_empty() {
        return Err(check_failed(
            path,
            &errors,
            format!("ldh check {path} lists every error; a game runs once it checks"),
        ));
    }
    Ok(checked.expect("a game whose files all parse is checked"))
}

/// `check_failed` (exit 4) for the game at `path` and its `errors`, at
/// least one, naming their count and the first, with `remedy`.
pub fn check_failed(path: &str, errors: &[ldh_diag::Diagnostic], remedy: String) -> CliError {
    let n = errors.len();
    let s = if n == 1 { "" } else { "s" };
    let first = &errors[0];
    let p = &first.primary;
    CliError::new(
        ErrorCode::CheckFailed,
        format!(
            "{path} does not check: {n} error{s}; the first is {}:{}:{}: {}: {}",
            p.file,
            p.line,
            p.col,
            first.code.name(),
            first.message
        ),
        remedy,
    )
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

    /// The error a run the guard stopped ends with, after `ticks` ticks.
    pub fn error(&self, stopped: Guarded<'_>, ticks: u32) -> CliError {
        let (what, of, fewer) = match stopped {
            Guarded::Run { logic_ticks } => (
                "run".to_owned(),
                format!(" of {logic_ticks}"),
                "--logic-ticks",
            ),
            Guarded::Test { name } => (
                format!("test {name}"),
                String::new(),
                "tests with --only ID",
            ),
        };
        CliError::new(
            ErrorCode::WallGuard,
            format!(
                "the {what} took more than {} s of host time, stopped after {ticks}{of} logic ticks",
                self.seconds
            ),
            format!(
                "host time ran out, not a budget of the game's: retry, raise --wall-guard SECONDS \
                 (up to 3600), or run fewer {fewer}"
            ),
        )
    }
}

/// What the wall guard stopped: the remedy names the verb's own way to ask
/// for less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guarded<'a> {
    /// `ldh run` or `ldh trace`, asked for `logic_ticks` ticks.
    Run { logic_ticks: u32 },
    /// One test of `ldh test`.
    Test { name: &'a str },
}

/// The code a run's error ends a run with: a test's error row carries it
/// too.
pub fn code_of(e: &RunError) -> ErrorCode {
    match e {
        RunError::Debug { .. } | RunError::TestDebug { .. } => ErrorCode::DebugCheck,
        e if e.is_step_budget() => ErrorCode::BudgetExhausted,
        RunError::UnknownScene { .. } | RunError::KeysOpposing { .. } => ErrorCode::BadRequest,
        // A test's `sav` file is the run's input, not a construct the
        // interpreter lacks (07 Revision 1536).
        RunError::Sav {
            problem: SavProblem::Unreadable(_),
            ..
        } => ErrorCode::IoFailed,
        RunError::Sav { .. } => ErrorCode::BadRequest,
        _ => ErrorCode::Unsupported,
    }
}

/// A run's error as the CLI error it ends with.
pub fn run_error(e: &RunError) -> CliError {
    let code = code_of(e);
    let remedy = match code {
        // No verb ends with one today: a debug check, at power-on or in a
        // tick, is the run's verdict (ldh_interp::Session::verdict).
        ErrorCode::DebugCheck => "fix what the check names, or pass --allow-debug to exit 0".into(),
        ErrorCode::BudgetExhausted => format!(
            "a loop or emit cycle runs away, or the tick is meant to be this long: \
             raise --step-budget N (default {})",
            ldh_interp::STEPS_PER_TICK
        ),
        _ if matches!(e, RunError::Sav { .. }) => {
            "give a file of the game's save RAM, read from the folder of the .ldh the test is in"
                .into()
        }
        ErrorCode::BadRequest if matches!(e, RunError::KeysOpposing { .. }) => {
            ldh_diag::Code::KeysOpposing.remedy_template().into()
        }
        ErrorCode::BadRequest => {
            "pass one of them to --scene, or leave it out to start in the game's start scene".into()
        }
        _ if matches!(e, RunError::Unsupported(u) if u.is_checker_defect()) => {
            "ldh check accepted what it refuses, a checker defect: report it, \
             and rewrite the code at the stop"
                .into()
        }
        _ => "ldh check accepts it, but the interpreter cannot run it yet; \
              run a game without it"
            .into(),
    };
    CliError::new(code, e.to_string(), remedy)
}
