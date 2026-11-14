//! The test runner (07 ▸ `ldh test`): each `test` block run on the
//! interpreter from power-on, in its scene when it names one, its own
//! statements carried out between ticks (harness.rs), as spike S2's driver
//! carried them out (`spikes/s2/plat_tests.py`).

use ldh_check::Checked;
use ldh_ir::ast::{Origin, TestDecl};

use crate::Interp;
use crate::error::RunError;
use crate::harness::Harness;
use crate::session::{Control, RunOptions};

/// Which tests to run, and the bound each tick runs under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestOptions {
    /// Only the test of this name (`--only ID`), read without case.
    pub only: Option<String>,
    pub step_budget: u32,
}

/// A place in the source: the file as the checker names it, a 1-based
/// line and column (in characters), and the text there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub text: String,
}

/// Why a test failed: the statement, and what it found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestFailure {
    pub at: Located,
    pub message: String,
}

/// How one test ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestOutcome {
    Passed,
    Failed(TestFailure),
    /// Every statement the interpreter runs passed, and these, which only
    /// the ROM measures, were not run (07 ▸ `ldh test`): not passed.
    RomOnly(Vec<Located>),
    /// The run stopped: a debug check, a limit, or a construct the
    /// interpreter does not run yet; `at` is the statement it stopped in.
    Stopped {
        at: Option<Located>,
        error: RunError,
    },
    /// The host's bound ran out during it (the wall guard).
    Interrupted,
}

/// One test's report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestReport {
    pub name: String,
    pub description: String,
    /// The `test` keyword's place.
    pub at: Located,
    /// The ticks the test ran.
    pub ticks: u32,
    pub outcome: TestOutcome,
}

/// Every test run, in source order; the run ends at the first
/// [`TestOutcome::Interrupted`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestRun {
    pub reports: Vec<TestReport>,
}

/// Why no test could run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestsError {
    /// `--only` names no test; the program's tests, in source order.
    UnknownTest { given: String, names: Vec<String> },
    /// The program has no typed AST (ldh check refuses it).
    Refused,
}

/// Runs the program's tests in source order, or the one `options.only`
/// names. `guard` is asked after every tick, so the host's wall guard can
/// stop the run.
pub fn run_tests(
    checked: &Checked<'_>,
    options: &TestOptions,
    guard: &mut dyn FnMut() -> Control,
) -> Result<TestRun, TestsError> {
    let typed = checked.typed.as_ref().ok_or(TestsError::Refused)?;
    // The typed AST lists declarations by name, not as written.
    let mut tests: Vec<&TestDecl> = typed.tests.iter().collect();
    tests.sort_by_key(|t| (t.origin.file, t.origin.span.start));
    if let Some(only) = &options.only {
        let names = tests.iter().map(|t| t.name.clone()).collect();
        tests.retain(|t| t.name.eq_ignore_ascii_case(only));
        if tests.is_empty() {
            return Err(TestsError::UnknownTest {
                given: only.clone(),
                names,
            });
        }
    }
    let mut run = TestRun::default();
    for test in tests {
        let report = one(checked, test, options.step_budget, guard);
        let stop = report.outcome == TestOutcome::Interrupted;
        run.reports.push(report);
        if stop {
            break;
        }
    }
    Ok(run)
}

fn one<'a>(
    checked: &'a Checked<'a>,
    test: &'a TestDecl,
    step_budget: u32,
    guard: &mut dyn FnMut() -> Control,
) -> TestReport {
    let report = |ticks, outcome| TestReport {
        name: test.name.clone(),
        description: test.description.clone(),
        at: locate(checked, &test.origin),
        ticks,
        outcome,
    };
    let typed = checked.typed.as_ref().expect("run_tests checked it");
    let start = RunOptions {
        scene: test.scene.map(|s| typed.scenes[s.index()].name.clone()),
        rand_seed: None,
        step_budget,
    };
    let interp = match Interp::start(checked, &start) {
        Ok(i) => i,
        Err(error) => return report(0, TestOutcome::Stopped { at: None, error }),
    };
    let mut h = Harness::new(checked, interp, step_budget, guard);
    let outcome = h.body(&test.body.block);
    report(h.ticks, outcome)
}

/// Where `o` is in the program's sources.
pub(crate) fn locate(checked: &Checked<'_>, o: &Origin) -> Located {
    let Some(file) = checked.program.files.get(o.file.0 as usize) else {
        return Located {
            file: String::new(),
            line: 0,
            col: 0,
            text: String::new(),
        };
    };
    let source = file.source();
    let start = (o.span.start as usize).min(source.len());
    let before = &source[..start];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    Located {
        file: file.file_name().to_owned(),
        line: before.matches('\n').count() as u32 + 1,
        col: source[line_start..start].chars().count() as u32 + 1,
        text: crate::model::origin_text(&checked.program, o).to_owned(),
    }
}
