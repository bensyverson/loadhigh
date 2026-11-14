//! `ldh test`: the game's test blocks on the interpreter (07 ▸ `ldh
//! test`). The runner is ldh-interp's ([`ldh_interp::run_tests`]); this
//! module keeps the wall guard's clock and renders one row per test.

use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{
    Limit, Located, RunError, STEPS_PER_TICK, TestOptions, TestOutcome, TestReport, TestsError,
};
use serde::Serialize;

use crate::Output;
use crate::args::TestArgs;
use crate::envelope;
use crate::error::CliError;
use crate::game::{self, WallGuard};

/// The word a test's row gives its outcome.
fn status(o: &TestOutcome) -> &'static str {
    match o {
        TestOutcome::Passed => "pass",
        TestOutcome::Failed(_) => "fail",
        TestOutcome::RomOnly(_) => "rom-only",
        TestOutcome::Stopped { .. } | TestOutcome::Interrupted => "error",
    }
}

/// What an error that stopped a test says.
fn stopped_message(error: &RunError) -> String {
    error.to_string()
}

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
        status: status(&r.outcome),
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
                check: match error {
                    RunError::Debug { check, .. } => Some(check.name()),
                    _ => None,
                },
                message: stopped_message(error),
            });
        }
        TestOutcome::Interrupted => {
            row.error = Some(Stopped {
                at: None,
                check: None,
                message: "the wall guard stopped it".into(),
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
fn text(reports: &[TestReport], counts: [usize; 4]) -> String {
    let mut out = String::new();
    for r in reports {
        out.push_str(&format!(
            "{} {} \"{}\"\n",
            r.name,
            status(&r.outcome),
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
                out.push_str(&format!("  {}\n", stopped_message(error)));
            }
            TestOutcome::Interrupted => out.push_str("  the wall guard stopped it\n"),
        }
    }
    let [pass, fail, rom_only, error] = counts;
    let n = reports.len();
    let s = if n == 1 { "" } else { "s" };
    out.push_str(&format!(
        "{n} test{s}: {pass} pass, {fail} fail, {rom_only} rom-only, {error} error\n"
    ));
    out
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
    let reports = &run.reports;
    let count = |s: &str| reports.iter().filter(|r| status(&r.outcome) == s).count();
    let counts = [
        count("pass"),
        count("fail"),
        count("rom-only"),
        count("error"),
    ];
    let stdout = if a.json {
        envelope::ok(&TestResult {
            target: game.target.name(),
            tests: reports.iter().map(row).collect(),
            pass: counts[0],
            fail: counts[1],
            rom_only: counts[2],
            error: counts[3],
        })
    } else {
        text(reports, counts)
    };
    // A run the wall guard or the step budget ended is exit 3, told apart
    // by its code; the rows above it still print.
    let interrupted = reports
        .iter()
        .find(|r| r.outcome == TestOutcome::Interrupted);
    let over_budget = reports.iter().find_map(|r| match &r.outcome {
        TestOutcome::Stopped {
            error:
                e @ RunError::Limit {
                    limit: Limit::StepBudget,
                    ..
                },
            ..
        } => Some((r, e)),
        _ => None,
    });
    let late = if let Some(r) = interrupted {
        Some(guard.error(&format!("test {}", r.name), r.ticks, None))
    } else {
        over_budget.map(|(r, e)| {
            let mut err = game::run_error(e.clone());
            err.message = format!("test {}: {}", r.name, err.message);
            err
        })
    };
    if let Some(e) = late {
        return Ok(Output {
            stdout,
            stderr: e.text(),
            exit: e.exit_code(),
        });
    }
    let failed = counts[1] + counts[3] > 0;
    Ok(Output {
        stdout,
        stderr: String::new(),
        exit: if failed {
            ExitCode::No
        } else {
            ExitCode::Success
        },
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
