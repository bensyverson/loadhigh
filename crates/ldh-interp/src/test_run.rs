//! The test runner (07 ▸ `ldh test`): each `test` block run on the
//! interpreter from power-on, in its scene when it names one, its own
//! statements carried out between ticks (harness.rs), as spike S2's driver
//! carried them out (S2's retired `plat_tests.py`).

use ldh_check::Checked;
use ldh_ir::ast::{Origin, TestDecl};

use crate::companion::{Companion, RomOutcome};
use crate::error::RunError;
use crate::harness::{Guard, Harness};
use crate::session::{Control, RunOptions, Verdict};
use crate::warn::Warnings;
use crate::{Interp, Placement};

/// Which tests to run, and the bound each tick runs under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestOptions {
    /// Only the test of this name (`--only ID`), read without case.
    pub only: Option<String>,
    pub step_budget: u32,
}

/// The files a test run's `sav` statements load (07 ▸ `ldh test`), which
/// the host reads: this crate reads no file itself.
pub trait SavFiles {
    /// The bytes of `path`, a `sav` string's value, written in `file` (the
    /// source file as the checker names it, which the host resolves the
    /// path from); or why it cannot, in words naming what it tried.
    fn read(&self, file: &str, path: &str) -> Result<Vec<u8>, String>;
}

impl<F: Fn(&str, &str) -> Result<Vec<u8>, String>> SavFiles for F {
    fn read(&self, file: &str, path: &str) -> Result<Vec<u8>, String> {
        self(file, path)
    }
}

/// A host that reads no files: every `sav` stops its test.
pub struct NoFiles;

impl SavFiles for NoFiles {
    fn read(&self, _: &str, _: &str) -> Result<Vec<u8>, String> {
        Err("this run reads no files".into())
    }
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

/// The status a test's row gives it (07 ▸ `ldh test`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestStatus {
    Pass,
    Fail,
    /// Not passed: the ROM measures what is left (07 ▸ `ldh test`).
    RomOnly,
    /// The run stopped in it, the host's guard included.
    Error,
}

impl TestStatus {
    /// The status as its row writes it.
    pub const fn word(self) -> &'static str {
        match self {
            TestStatus::Pass => "pass",
            TestStatus::Fail => "fail",
            TestStatus::RomOnly => "rom-only",
            TestStatus::Error => "error",
        }
    }

    /// Whether a test of this status makes the run's answer no.
    pub const fn fails(self) -> bool {
        matches!(self, TestStatus::Fail | TestStatus::Error)
    }
}

impl TestOutcome {
    pub fn status(&self) -> TestStatus {
        match self {
            TestOutcome::Passed => TestStatus::Pass,
            TestOutcome::Failed(_) => TestStatus::Fail,
            TestOutcome::RomOnly(_) => TestStatus::RomOnly,
            TestOutcome::Stopped { .. } | TestOutcome::Interrupted => TestStatus::Error,
        }
    }
}

/// How many tests ended in each status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TestCounts {
    pub pass: usize,
    pub fail: usize,
    pub rom_only: usize,
    pub error: usize,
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
    /// How it ended on the companion, when one ran beside the interpreter
    /// (companion.rs).
    pub rom: Option<RomOutcome>,
}

/// Every test run, in source order; the run ends at the first
/// [`TestOutcome::Interrupted`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestRun {
    pub reports: Vec<TestReport>,
    /// The tests' runs' warnings (warn.rs), each site's once across the
    /// whole run however many tests reach it, in the order they first
    /// warned (rulings ▸ Eighty-ninth round 4, question 571 (c)); a test
    /// whose power-on stopped gives none, as `ldh run`'s does not.
    pub warnings: Vec<ldh_diag::Diagnostic>,
}

impl TestRun {
    pub fn counts(&self) -> TestCounts {
        let mut c = TestCounts::default();
        for r in &self.reports {
            match r.outcome.status() {
                TestStatus::Pass => c.pass += 1,
                TestStatus::Fail => c.fail += 1,
                TestStatus::RomOnly => c.rom_only += 1,
                TestStatus::Error => c.error += 1,
            }
        }
        c
    }

    /// What the run answers: the host's guard if it ended the run (it
    /// stops the run, so nothing after it ran), else the first test the
    /// step budget stopped, else no if a test failed or stopped, else
    /// holds; no tests at all holds (07: "0 all pass").
    pub fn verdict(&self) -> Verdict<'_> {
        if let Some(r) = self
            .reports
            .iter()
            .find(|r| r.outcome == TestOutcome::Interrupted)
        {
            return Verdict::WallGuard {
                ticks: r.ticks,
                test: Some(&r.name),
            };
        }
        let bad_keys = self.reports.iter().find_map(|r| match &r.outcome {
            TestOutcome::Stopped {
                error: error @ RunError::KeysOpposing { .. },
                ..
            } => Some((r, error)),
            _ => None,
        });
        if let Some((r, error)) = bad_keys {
            return Verdict::BadKeys {
                error,
                test: Some(&r.name),
            };
        }
        let over_budget = self.reports.iter().find_map(|r| match &r.outcome {
            TestOutcome::Stopped { error, .. } if error.is_step_budget() => Some((r, error)),
            _ => None,
        });
        if let Some((r, error)) = over_budget {
            return Verdict::StepBudget {
                error,
                test: Some(&r.name),
            };
        }
        if self.reports.iter().any(|r| r.outcome.status().fails()) {
            Verdict::No
        } else {
            Verdict::Holds
        }
    }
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
/// stop the run; a stop takes effect before the next tick, in this test or
/// a later one, so a test whose last tick met it finished.
pub fn run_tests(
    checked: &Checked<'_>,
    options: &TestOptions,
    guard: &mut dyn FnMut() -> Control,
) -> Result<TestRun, TestsError> {
    run_tests_on(checked, options, guard, None)
}

/// [`run_tests`] with `rom` run beside the interpreter in lockstep, each
/// test it can run on it from a fresh power-on (companion.rs), and each
/// it cannot reported [`RomOutcome::Skipped`] with why (rom_reads.rs).
pub fn run_tests_on(
    checked: &Checked<'_>,
    options: &TestOptions,
    guard: &mut dyn FnMut() -> Control,
    rom: Option<&mut dyn Companion>,
) -> Result<TestRun, TestsError> {
    run_tests_placed(
        checked,
        options,
        &Placement::default(),
        &NoFiles,
        guard,
        rom,
    )
}

/// [`run_tests_on`] with each test's interpreter given `placement`, what
/// the compiler's placement decides that a run reads (`Placement`), as
/// [`crate::play_placed`] gives a run's, and its `sav` files read by
/// `files`.
pub fn run_tests_placed(
    checked: &Checked<'_>,
    options: &TestOptions,
    placement: &Placement,
    files: &dyn SavFiles,
    guard: &mut dyn FnMut() -> Control,
    mut rom: Option<&mut dyn Companion>,
) -> Result<TestRun, TestsError> {
    let typed = checked.runnable().ok_or(TestsError::Refused)?;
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
    let mut guard = Guard::new(guard);
    let mut warnings = Warnings::default();
    for test in tests {
        let report = one(
            checked,
            test,
            (options.step_budget, placement, files),
            (
                &mut guard,
                rom.as_mut().map(|c| &mut **c as &mut dyn Companion),
            ),
            &mut warnings,
        );
        let stop = report.outcome == TestOutcome::Interrupted;
        run.reports.push(report);
        if stop {
            break;
        }
    }
    run.warnings = warnings.list().to_vec();
    Ok(run)
}

/// One test's report; `warnings` holds the run's so far, and gains this
/// test's: each test's interpreter starts with them, so a site an earlier
/// test warned at does not warn again.
fn one<'a>(
    checked: &'a Checked<'a>,
    test: &'a TestDecl,
    (step_budget, placement, files): (u32, &Placement, &dyn SavFiles),
    (guard, rom): (&mut Guard<'_>, Option<&mut dyn Companion>),
    warnings: &mut Warnings,
) -> TestReport {
    let report = |ticks, outcome, rom| TestReport {
        name: test.name.clone(),
        description: test.description.clone(),
        at: locate(checked, &test.origin),
        ticks,
        outcome,
        rom,
    };
    let typed = checked.runnable().expect("run_tests checked it");
    let start = RunOptions {
        scene: test.scene.map(|s| typed.scenes[s.index()].name.clone()),
        rand_seed: None,
        step_budget,
        battery: None,
        // The characters the program's texts show, which the host handed
        // through its placement (`ldh test`): a restored scalar past the
        // BMP draws itself, as on the ROM (05 ▸ Save/SRAM).
        save_glyphs: placement.save_glyphs.clone(),
        arrays: false,
    };
    // A copy, so a power-on that stops loses none of the earlier tests'.
    let interp = Interp::ready(checked, &start).and_then(|mut i| {
        i.world.warnings = warnings.clone();
        i.power_on()
    });
    let interp = match interp {
        Ok(i) => i,
        Err(error) => {
            let rom = rom.map(|_| RomOutcome::Error("the interpreter's power-on stopped".into()));
            return report(0, TestOutcome::Stopped { at: None, error }, rom);
        }
    };
    let mut interp = interp;
    interp.set_placement(placement.clone());
    let mut skipped = None;
    if let Some(c) = &rom {
        interp.set_shape(crate::TraceShape::from_layout(c.layout()));
        skipped = crate::rom_reads::rom_refusal(checked, test, c.layout())
            .map(|(at, why)| RomOutcome::Skipped { at: Some(at), why });
    }
    let power_on = rom.is_some().then(|| interp.record());
    let mut h = Harness::new(checked, interp, step_budget, guard, files);
    let mut rom_end = skipped;
    if let (Some(c), Some(power_on), None) = (rom, power_on, &rom_end) {
        match c.begin(&power_on) {
            Ok(()) => h.with_companion(c),
            Err(end) => rom_end = Some(end),
        }
    }
    let outcome = h.body(&test.body.block);
    *warnings = h.warnings().clone();
    let rom = rom_end.or_else(|| h.finish_rom());
    report(h.ticks, outcome, rom)
}

/// Where `o` is in the program's sources.
pub(crate) fn locate(checked: &Checked<'_>, o: &Origin) -> Located {
    locate_in(&checked.program, o)
}

/// Where `o` is in `program`'s sources.
pub(crate) fn locate_in(program: &ldh_check::CheckedProgram<'_>, o: &Origin) -> Located {
    let Some(file) = program.files.get(o.file.0 as usize) else {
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
        text: crate::model::origin_text(program, o).to_owned(),
    }
}
