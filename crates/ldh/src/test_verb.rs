//! `ldh test`: the game's test blocks on the interpreter (07 ▸ `ldh
//! test`), and with `--on rom` or `--on both` on the ROM it builds beside
//! it (test_rom.rs). The runner is ldh-interp's
//! ([`ldh_interp::run_tests_on`]), and so are each test's status and what
//! the run answers ([`TestRun::verdict`]); this module keeps the wall
//! guard's clock, builds the ROM, maps the verdict to an exit, and renders
//! one row per test.

use ldh_diag::text::{Color, render};
use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{
    Companion, Located, RomOutcome, STEPS_PER_TICK, TestOptions, TestOutcome, TestReport, TestRun,
    TestsError, Verdict,
};
use serde::Serialize;

use crate::Output;
use crate::args::TestArgs;
use crate::args_interp::On;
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
    /// The interpreter's own status, beside the ROM's (`--on both`).
    #[serde(skip_serializing_if = "Option::is_none")]
    interp_status: Option<&'static str>,
    /// How it went on the ROM (`--on rom` and `--on both`).
    #[serde(skip_serializing_if = "Option::is_none")]
    rom: Option<RomRow<'a>>,
}

/// A test's row on the ROM.
#[derive(Serialize)]
struct RomRow<'a> {
    status: &'static str,
    /// What the ROM side says of it: why it was skipped or stopped, or
    /// where it diverged; None for a pass or a failure, whose message is
    /// the interpreter's (the two agreed).
    message: Option<String>,
    at: Option<Place<'a>>,
    tick: Option<u32>,
    path: Option<&'a str>,
    interpreter: Option<&'a str>,
    rom: Option<&'a str>,
}

/// A test's status on the ROM, as its row writes it: a test that agreed
/// with the interpreter at every tick has the interpreter's verdict, as
/// the expects read the same values on both (ldh-interp companion.rs).
fn rom_status(r: &TestReport) -> Option<&'static str> {
    Some(match r.rom.as_ref()? {
        // A companion that ran a test to its end judged every statement
        // only the ROM can (its measurements, `screen`), so a test the
        // interpreter left at those passes on the ROM.
        RomOutcome::Agreed => match &r.outcome {
            TestOutcome::Passed | TestOutcome::RomOnly(_) => "pass",
            TestOutcome::Failed(_) => "fail",
            TestOutcome::Stopped { .. } | TestOutcome::Interrupted => "error",
        },
        RomOutcome::Skipped { .. } => "skipped",
        RomOutcome::Diverged { .. } => "diverged",
        RomOutcome::Failed { .. } => "fail",
        RomOutcome::Error(_) => "error",
    })
}

/// Worst first: what a row of both statuses says.
fn rank(status: &str) -> u8 {
    match status {
        "error" => 4,
        "diverged" => 3,
        "fail" => 2,
        "skipped" | "rom-only" => 1,
        _ => 0,
    }
}

/// Whether a status makes the run's answer no.
fn fails(status: &str) -> bool {
    rank(status) >= 2
}

/// The status a row gives: the interpreter's, the ROM's, or the worse; a
/// test the interpreter left `rom-only` takes the ROM's, which judged
/// what it left.
fn status(r: &TestReport, on: On) -> &'static str {
    let interp = r.outcome.status().word();
    match (on, rom_status(r)) {
        (On::Interp, _) | (_, None) => interp,
        (On::Rom, Some(rom)) => rom,
        (On::Both, Some(rom)) if matches!(r.outcome, TestOutcome::RomOnly(_)) => rom,
        (On::Both, Some(rom)) if rank(rom) >= rank(interp) => rom,
        (On::Both, Some(_)) => interp,
    }
}

fn rom_row(r: &TestReport) -> Option<RomRow<'_>> {
    let status = rom_status(r)?;
    let mut row = RomRow {
        status,
        message: None,
        at: None,
        tick: None,
        path: None,
        interpreter: None,
        rom: None,
    };
    match r.rom.as_ref()? {
        RomOutcome::Agreed => {
            if status == "error" {
                row.message = Some(INTERP_STOPPED.into());
            }
        }
        RomOutcome::Skipped { at, why } => {
            row.message = Some(why.clone());
            row.at = at.as_ref().map(Place::from);
        }
        RomOutcome::Diverged {
            tick,
            path,
            interpreter,
            rom,
        } => {
            row.message = Some(diverged(*tick, path, interpreter, rom));
            row.tick = Some(*tick);
            row.path = Some(path);
            row.interpreter = Some(interpreter);
            row.rom = Some(rom);
        }
        RomOutcome::Failed { at, message } => {
            row.message = Some(message.clone());
            row.at = Some(Place::from(at));
        }
        RomOutcome::Error(e) => row.message = Some(e.clone()),
    }
    Some(row)
}

/// What a ROM row says when the interpreter beside it stopped.
const INTERP_STOPPED: &str = "the interpreter, which judges the ROM's expects beside it, stopped";

fn diverged(tick: u32, path: &str, interpreter: &str, rom: &str) -> String {
    format!("at tick {tick}, {path} is {interpreter} on the interpreter and {rom} on the ROM")
}

fn row(r: &TestReport, on: On) -> TestRow<'_> {
    let mut row = TestRow {
        name: &r.name,
        description: &r.description,
        file: &r.at.file,
        line: r.at.line,
        status: status(r, on),
        ticks: r.ticks,
        failure: None,
        rom_only: Vec::new(),
        error: None,
        interp_status: (on == On::Both).then(|| r.outcome.status().word()),
        rom: rom_row(r),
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
    /// Where the tests ran: `interp`, `rom` or `both`.
    on: &'static str,
    tests: Vec<TestRow<'a>>,
    pass: usize,
    fail: usize,
    rom_only: usize,
    error: usize,
    /// On the ROM: tests it could not run, and tests that diverged.
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diverged: Option<usize>,
}

/// Each status's count over the rows as `on` gives them.
#[derive(Clone, Copy, Default)]
struct Counts {
    pass: usize,
    fail: usize,
    rom_only: usize,
    error: usize,
    skipped: usize,
    diverged: usize,
}

fn counts(reports: &[TestReport], on: On) -> Counts {
    let mut c = Counts::default();
    for r in reports {
        match status(r, on) {
            "pass" => c.pass += 1,
            "fail" => c.fail += 1,
            "rom-only" => c.rom_only += 1,
            "skipped" => c.skipped += 1,
            "diverged" => c.diverged += 1,
            _ => c.error += 1,
        }
    }
    c
}

fn located(l: &Located) -> String {
    format!("  {}:{}:{}: {}\n", l.file, l.line, l.col, l.text)
}

/// The lines a row's ROM side adds: its status beside the interpreter's
/// (`--on both`), and what the ROM side says of it.
fn rom_lines(r: &TestReport, on: On) -> String {
    let Some(rom) = rom_row(r) else {
        return String::new();
    };
    let mut out = String::new();
    if on == On::Both {
        out.push_str(&format!(
            "  interp: {}, rom: {}\n",
            r.outcome.status().word(),
            rom.status
        ));
    }
    if let Some(at) = &rom.at {
        out.push_str(&format!(
            "  rom: {}:{}:{}: {}\n",
            at.file, at.line, at.col, at.statement
        ));
    }
    if let Some(m) = &rom.message {
        out.push_str(&format!("  rom: {m}\n"));
    }
    out
}

/// One row per test, the lines under it, then the counts.
fn text(reports: &[TestReport], on: On) -> String {
    let mut out = String::new();
    for r in reports {
        out.push_str(&format!(
            "{} {} \"{}\"\n",
            r.name,
            status(r, on),
            r.description
        ));
        out.push_str(&rom_lines(r, on));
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
    let c = counts(reports, on);
    if on == On::Interp {
        out.push_str(&format!(
            "{n} test{s}: {} pass, {} fail, {} rom-only, {} error\n",
            c.pass, c.fail, c.rom_only, c.error
        ));
    } else {
        out.push_str(&format!(
            "{n} test{s} on {}: {} pass, {} fail, {} diverged, {} skipped, {} rom-only, {} error\n",
            on.word(),
            c.pass,
            c.fail,
            c.diverged,
            c.skipped,
            c.rom_only,
            c.error
        ));
    }
    out
}

/// The rows and counts `ldh test` prints for `run` on `on`, as text.
pub fn report_text(run: &TestRun, on: On) -> String {
    text(&run.reports, on)
}

/// The verdict as an exit, or as the exit-3 error it ends with. On the
/// ROM or both, the rows answer: no when a row fails, diverged or errs (07
/// ▸ `ldh test`), so under `--on rom`, whose rows are the ROM's, a test the
/// ROM skipped does not fail the run though the interpreter failed it.
fn verdict_exit(run: &TestRun, guard: &WallGuard, on: On) -> Result<ExitCode, CliError> {
    let rows_fail = run.reports.iter().any(|r| fails(status(r, on)));
    match run.verdict() {
        Verdict::Holds | Verdict::No if on != On::Interp => Ok(if rows_fail {
            ExitCode::No
        } else {
            ExitCode::Success
        }),
        Verdict::Holds => Ok(ExitCode::Success),
        Verdict::No => Ok(ExitCode::No),
        Verdict::StepBudget { error, test } | Verdict::BadKeys { error, test } => {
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

/// A test's `sav "path"` file (07 ▸ `ldh test`): `path` from the
/// directory of `file`, the source file the statement is written in (as
/// the checker names it, from where `ldh` runs), as an asset's path is
/// read from its game's folder; or why not, naming the path tried.
pub fn read_sav(file: &str, path: &str) -> Result<Vec<u8>, String> {
    let dir = std::path::Path::new(file)
        .parent()
        .unwrap_or(std::path::Path::new(""));
    let tried = dir.join(path);
    std::fs::read(&tried).map_err(|e| format!("cannot read {}: {e}", tried.display()))
}

/// `ldh test`.
pub fn test_verb(a: &TestArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let game = game::load(path, a.target)?;
    let checked = game::check(path, &game)?;
    let options = TestOptions {
        only: a.only.clone(),
        step_budget: a.step_budget.unwrap_or(STEPS_PER_TICK),
    };
    let guard = WallGuard::new(a.wall_guard);
    // A parted sprite's part changes stream by its slots' tiles, which the
    // interpreter reads from the placement, ROM or not (question 803 (a)).
    let mut placement = crate::shot::placement_for(path, &checked, None)?;
    // The glyphs the game's texts show, so a test's restore maps a saved
    // text's codes back through them, a named glyph as itself: `ldh run`
    // hands the same walk (`ldh_ir::sav::save_glyphs`); 05 ▸ Save/SRAM.
    placement.save_glyphs = checked.runnable().map(ldh_ir::sav::save_glyphs);
    let mut rom = match a.on {
        On::Interp => None,
        On::Rom | On::Both => Some(crate::test_rom::build_for_tests(path, &game, &checked)?),
    };
    let companion = rom.as_mut().and_then(|r| r.companion());
    let mut run = ldh_interp::run_tests_placed(
        &checked,
        &options,
        &placement,
        &read_sav,
        &mut || guard.control(),
        companion.map(|c| c as &mut dyn Companion),
    )
    .map_err(tests_error)?;
    if let Some(refused) = rom.as_ref().and_then(|r| r.refusal()) {
        for r in &mut run.reports {
            r.rom = Some(RomOutcome::Error(refused.to_owned()));
        }
    }
    let on = a.on;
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
    let verdict = verdict_exit(&run, &guard, on);
    let counts = counts(&run.reports, on);
    let result = || TestResult {
        target: game.target.name(),
        on: on.word(),
        tests: run.reports.iter().map(|r| row(r, on)).collect(),
        pass: counts.pass,
        fail: counts.fail,
        rom_only: counts.rom_only,
        error: counts.error,
        skipped: (on != On::Interp).then_some(counts.skipped),
        diverged: (on != On::Interp).then_some(counts.diverged),
    };
    let stdout = match (&verdict, a.json) {
        (Ok(_), true) => envelope::ok_warning(&result(), &warnings),
        // Exit 3 is an error, told apart by its code; the rows it left
        // are its result (review rv72).
        (Err(e), true) => envelope::error_with(e, &result(), &warnings),
        (_, false) => text(&run.reports, on),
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
