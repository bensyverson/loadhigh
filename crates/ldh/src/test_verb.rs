//! `ldh test`: the game's test blocks on the interpreter (07 ▸ `ldh
//! test`). The runner is ldh-interp's ([`ldh_interp::run_tests`]), and so
//! are each test's status and what the run answers ([`TestRun::verdict`]);
//! this module keeps the wall guard's clock, maps the verdict to an exit,
//! and renders one row per test.

use ldh_diag::text::{Color, render};
use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{
    Located, STEPS_PER_TICK, TestCounts, TestOptions, TestOutcome, TestReport, TestRun, TestsError,
    Verdict,
};
use serde::Serialize;

use crate::Output;
use crate::args::TestArgs;
use crate::envelope;
use crate::error::CliError;
use crate::game::{self, Guarded, WallGuard};

/// What a test the wall guard stopped says.
const INTERRUPTED: &str = "the wall guard stopped it";

/// The CLI's warning for a game with no test block.
const NO_TESTS: &str = "the game has no test blocks; `ldh help tests` shows how to write one";

#[derive(Serialize)]
struct Place<'a> {
    file: &'a str,
    line: u32,
    col: u32,
    statement: &'a str,
}

impl<'a> From<&'a Located> for Place<'a> {
    fn from(l: &'a Located) -> Self {
        Place {
            file: &l.file,
            line: l.line,
            col: l.col,
            statement: &l.text,
        }
    }
}

#[derive(Serialize)]
struct Failure<'a> {
    #[serde(flatten)]
    at: Place<'a>,
    message: &'a str,
}

#[derive(Serialize)]
struct Stopped<'a> {
    #[serde(flatten)]
    at: Option<Place<'a>>,
    /// The code the error ends a run with (`debug_check`,
    /// `budget_exhausted`, `wall_guard`, `unsupported`).
    code: ErrorCode,
    /// The debug check's short name, when a debug check stopped it.
    check: Option<&'static str>,
    message: String,
}

#[derive(Serialize)]
struct TestRow<'a> {
    name: &'a str,
    description: &'a str,
    file: &'a str,
    line: u32,
    status: &'static str,
    ticks: u32,
    failure: Option<Failure<'a>>,
    rom_only: Vec<Place<'a>>,
    error: Option<Stopped<'a>>,
}

fn row(r: &TestReport) -> TestRow<'_> {
    let mut row = TestRow {
        name: &r.name,
        description: &r.description,
        file: &r.at.file,
        line: r.at.line,
        status: r.outcome.status().word(),
        ticks: r.ticks,
        failure: None,
        rom_only: Vec::new(),
        error: None,
    };
    match &r.outcome {
        TestOutcome::Passed => {}
        TestOutcome::Failed(f) => {
            row.failure = Some(Failure {
                at: (&f.at).into(),
                message: &f.message,
            });
        }
        TestOutcome::RomOnly(at) => row.rom_only = at.iter().map(Place::from).collect(),
        TestOutcome::Stopped { at, error } => {
            row.error = Some(Stopped {
                at: at.as_ref().map(Place::from),
                code: game::code_of(error),
                check: error.debug_check().map(|c| c.name()),
                message: error.to_string(),
            });
        }
        TestOutcome::Interrupted => {
            row.error = Some(Stopped {
                at: None,
                code: ErrorCode::WallGuard,
                check: None,
                message: INTERRUPTED.into(),
            });
        }
    }
    row
}

#[derive(Serialize)]
struct TestResult<'a> {
    target: &'a str,
    tests: Vec<TestRow<'a>>,
    pass: usize,
    fail: usize,
    rom_only: usize,
    error: usize,
}

fn located(l: &Located) -> String {
    format!("  {}:{}:{}: {}\n", l.file, l.line, l.col, l.text)
}

/// One row per test, the lines under it, then the counts.
fn text(reports: &[TestReport], c: TestCounts) -> String {
    let mut out = String::new();
    for r in reports {
        out.push_str(&format!(
            "{} {} \"{}\"\n",
            r.name,
            r.outcome.status().word(),
            r.description
        ));
        match &r.outcome {
            TestOutcome::Passed => {}
            TestOutcome::Failed(f) => {
                out.push_str(&located(&f.at));
                out.push_str(&format!("  {}\n", f.message));
            }
            TestOutcome::RomOnly(at) => at.iter().for_each(|l| out.push_str(&located(l))),
            TestOutcome::Stopped { at, error } => {
                if let Some(l) = at {
                    out.push_str(&located(l));
                }
                out.push_str(&format!("  {error}\n"));
            }
            TestOutcome::Interrupted => out.push_str(&format!("  {INTERRUPTED}\n")),
        }
    }
    let n = reports.len();
    let s = if n == 1 { "" } else { "s" };
    out.push_str(&format!(
        "{n} test{s}: {} pass, {} fail, {} rom-only, {} error\n",
        c.pass, c.fail, c.rom_only, c.error
    ));
    out
}

/// The verdict as an exit, or as the exit-3 error it ends with.
fn verdict_exit(run: &TestRun, guard: &WallGuard) -> Result<ExitCode, CliError> {
    match run.verdict() {
        Verdict::Holds => Ok(ExitCode::Success),
        Verdict::No => Ok(ExitCode::No),
        Verdict::StepBudget { error, test } => {
            let mut e = game::run_error(error);
            if let Some(name) = test {
                e.message = format!("test {name}: {}", e.message);
            }
            Err(e)
        }
        Verdict::WallGuard { ticks, test } => {
            // A test run's verdict always names its test.
            let name = test.unwrap_or_default();
            Err(guard.error(Guarded::Test { name }, ticks))
        }
    }
}

/// `ldh test`.
pub fn test_verb(a: &TestArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let game = game::load(path, a.target)?;
    let checked = ldh_check::check(&game.parses);
    let options = TestOptions {
        only: a.only.clone(),
        step_budget: a.step_budget.unwrap_or(STEPS_PER_TICK),
    };
    let guard = WallGuard::new(a.wall_guard);
    let run =
        ldh_interp::run_tests(&checked, &options, &mut || guard.control()).map_err(tests_error)?;
    let counts = run.counts();
    // The runs' warnings, each site's once across the tests (question 571
    // (c)), printed as `ldh run` prints its own: a diagnostic, as `ldh
    // check` prints one, ahead of the CLI's warnings.
    let run_warnings: Vec<String> = run
        .warnings
        .iter()
        .map(|d| render(d, Color::Never).trim_end().to_owned())
        .collect();
    let mut warnings = run_warnings.clone();
    if run.reports.is_empty() {
        warnings.push(NO_TESTS.to_owned());
    }
    let verdict = verdict_exit(&run, &guard);
    let result = || TestResult {
        target: game.target.name(),
        tests: run.reports.iter().map(row).collect(),
        pass: counts.pass,
        fail: counts.fail,
        rom_only: counts.rom_only,
        error: counts.error,
    };
    let stdout = match (&verdict, a.json) {
        (Ok(_), true) => envelope::ok_warning(&result(), &warnings),
        // Exit 3 is an error, told apart by its code; the rows it left
        // are its result (review rv72).
        (Err(e), true) => envelope::error_with(e, &result(), &warnings),
        (_, false) => text(&run.reports, counts),
    };
    let mut stderr = String::new();
    if !a.json {
        for w in &run_warnings {
            stderr.push_str(&format!("{w}\n"));
        }
        for w in &warnings[run_warnings.len()..] {
            stderr.push_str(&format!("warning: {w}\n"));
        }
    }
    let exit = match verdict {
        Ok(exit) => exit,
        Err(e) => {
            stderr.push_str(&e.text());
            e.exit_code()
        }
    };
    Ok(Output {
        stdout,
        stderr,
        exit,
    })
}

fn tests_error(e: TestsError) -> CliError {
    match e {
        TestsError::UnknownTest { given, names } => CliError::new(
            ErrorCode::BadRequest,
            format!("no test `{given}`; the game's tests: {}", names.join(", ")),
            "pass one of them to --only, or leave it out to run them all",
        ),
        TestsError::Refused => CliError::new(
            ErrorCode::Unsupported,
            format!("the interpreter does not run {} yet", ldh_interp::REFUSED),
            "ldh check accepts it, but the interpreter cannot run it yet",
        ),
    }
}
