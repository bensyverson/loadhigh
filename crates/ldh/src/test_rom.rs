//! `ldh test --on rom` and `--on both`'s machine: the built ROM in gbcli,
//! run tick by tick beside the interpreter (ldh-interp companion.rs)
//! through ldh-oracle's harness, the ROM's state read through the layout
//! map and compared with the interpreter's by ldh-oracle's comparison
//! after every tick. A test's writes between ticks reach the ROM as pokes
//! of the fields they changed (ldh-oracle steps.rs ▸ pokes_between).
//! `display`, `measured` and `sound` are left out of the comparison: the
//! ROM reads them a boundary late (ldh-oracle ▸ run_rom), and no `expect`
//! the ROM side admits reads them.

use std::path::{Path, PathBuf};

use ldh_gbcli::measure::MeasureError;
use ldh_interp::{Companion, RomOutcome};
use ldh_ir::{Button, Layout, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Steps, Symbols, pokes_between};
use ldh_oracle::{FieldValue, Scope, compare};

use crate::build;
use crate::error::CliError;

/// The ROM a test run builds and every test's machine on it.
pub struct RomCompanion {
    gbcli: PathBuf,
    work: PathBuf,
    rom: PathBuf,
    layout: Layout,
    plan: Plan,
    scope: Scope,
    /// The running test's session, and its last record on the
    /// interpreter's side (the state the ROM holds now, where they agree).
    run: Option<(Serve, Steps, TraceRecord)>,
    tests: u32,
}

impl RomCompanion {
    /// The machine for the ROM at `rom` of the game at `path`, its `.sym`
    /// beside it, laid out as `layout`; gbcli's sessions live in `work`.
    pub fn new(
        path: &str,
        gbcli: &Path,
        work: &Path,
        rom: &Path,
        layout: Layout,
    ) -> Result<RomCompanion, CliError> {
        let sym = rom.with_extension("sym");
        let text = std::fs::read_to_string(&sym).map_err(|e| build::io_error(&sym, &e))?;
        let plan = Plan::new(&layout, &Symbols::parse(&text))
            .map_err(|e| crate::measure::harness_error(path, MeasureError::Harness(e)))?;
        let store = work.join(".gbcli");
        std::fs::create_dir_all(&store).map_err(|e| build::io_error(&store, &e))?;
        Ok(RomCompanion {
            gbcli: gbcli.to_owned(),
            work: work.to_owned(),
            rom: rom.to_owned(),
            scope: plan.scope(),
            layout,
            plan,
            run: None,
            tests: 0,
        })
    }
}

/// The parts of a record the companion compares: what an `expect` can
/// read, without the reads a boundary late.
fn compared(r: &TraceRecord) -> TraceRecord {
    let mut r = r.clone();
    r.display = None;
    r.measured = None;
    r.sound = None;
    r
}

fn shown(v: Option<&FieldValue>) -> String {
    v.map_or_else(|| "absent".to_owned(), ToString::to_string)
}

impl Companion for RomCompanion {
    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn begin(&mut self, power_on: &TraceRecord) -> Result<(), RomOutcome> {
        self.end();
        self.tests += 1;
        let session = format!("test-{}", self.tests);
        let error = |e: ldh_gbcli::HarnessError| RomOutcome::Error(e.to_string());
        let mut serve =
            Serve::start(&self.gbcli, &self.work, Some((&session, &self.rom))).map_err(error)?;
        let steps = Steps::start(&mut serve, &self.plan).map_err(error)?;
        self.run = Some((serve, steps, power_on.clone()));
        Ok(())
    }

    fn tick(
        &mut self,
        held: &[Button],
        before: &TraceRecord,
        after: &TraceRecord,
    ) -> Result<(), RomOutcome> {
        let Some((serve, steps, last)) = self.run.as_mut() else {
            return Err(RomOutcome::Error("no ROM session".into()));
        };
        let pokes = pokes_between(&self.plan, last, before)
            .map_err(|why| RomOutcome::Skipped { at: None, why })?;
        let rom = steps
            .tick(serve, &self.plan, held, &pokes)
            .map_err(|e| RomOutcome::Error(e.to_string()))?;
        *last = after.clone();
        let c = compare(&[compared(after)], &[compared(&rom)], &self.scope, "rom");
        // An empty comparison would agree with anything.
        if c.fields == 0 {
            return Err(RomOutcome::Error(
                "the layout names no field the interpreter traces".into(),
            ));
        }
        match c.first() {
            None => Ok(()),
            Some(d) => Err(RomOutcome::Diverged {
                tick: d.tick,
                path: d.path.clone(),
                interpreter: shown(d.interpreter.as_ref()),
                rom: shown(d.other.as_ref()),
            }),
        }
    }

    fn end(&mut self) {
        self.run = None;
    }
}

/// The ROM `ldh test --on rom` built for a run, in a folder removed when
/// the run ends: its machine, or the backend's refusal, which each test
/// then reports by name (never a pass).
pub struct RomBuild {
    work: PathBuf,
    built: Result<RomCompanion, String>,
}

impl RomBuild {
    /// The machine, when the program built.
    pub fn companion(&mut self) -> Option<&mut RomCompanion> {
        self.built.as_mut().ok()
    }

    /// The backend's refusal, when it did not.
    pub fn refusal(&self) -> Option<&str> {
        self.built.as_ref().err().map(String::as_str)
    }
}

impl Drop for RomBuild {
    fn drop(&mut self) {
        self.built = Err(String::new());
        let _ = std::fs::remove_dir_all(&self.work);
    }
}

/// Builds the game at `path` (loaded as `g`, checked as `checked`) as
/// `ldh build` does, into a scratch folder. A construct the backend
/// refuses (`unsupported`) is the run's refusal; any other failure (no
/// gbcli, art it cannot convert) is the verb's error.
pub fn build_for_tests(
    path: &str,
    g: &crate::game::Game,
    checked: &ldh_check::Checked<'_>,
) -> Result<RomBuild, CliError> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("ldh-test-{}-{nanos}", std::process::id()));
    let rom = work.join("game.gb");
    let mut out = RomBuild {
        work: work.clone(),
        built: Err(String::new()),
    };
    match build::build_into(path, g, checked, &rom, &ldh_opt::Passes::default()) {
        Ok(layout) => {
            out.built = Ok(RomCompanion::new(
                path,
                &build::gbcli(),
                &work,
                &rom,
                layout,
            )?);
        }
        Err(e) if e.code == ldh_help::ErrorCode::Unsupported => {
            out.built = Err(format!(
                "the backend does not build the program: {}",
                e.message
            ));
        }
        Err(e) => return Err(e),
    }
    Ok(out)
}
