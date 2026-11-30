//! One test's run (07 ▸ `ldh test`): its plain statements (`let`, a call)
//! run as a proc body runs, and each test statement, which reaches the
//! harness as a [`Wait::Harness`], is carried out between ticks. The
//! statements mean what spike S2's driver made them mean
//! (S2's retired `plat_tests.py`): `press` is one tick with the buttons held,
//! `hold b for n` n ticks then lets go, `hold b until c within n` keeps b
//! held until a `release`, `expect within n` tests now and after each of n
//! ticks, and `set` writes between ticks. The test's statements between
//! two ticks get the step budget afresh, apart from the ticks' (review
//! rv72), and a failed condition's message shows the values its sides had
//! when the condition read them (harness_show.rs).

use std::collections::BTreeSet;

use ldh_check::Checked;
use ldh_ir::Button;
use ldh_ir::ast::{Expr, ExprKind, Stmt, StmtKind, TestStmt};
use ldh_tables::RandStream;

use crate::Interp;
use crate::companion::{Companion, Observation, RomOutcome};
use crate::error::{Fault, Limit, RunError, SavProblem, Unsupported};
use crate::exec::{Exec, Outcome, Running};
use crate::harness_show::{reads_rom_only, sides};
use crate::memory::OwnerId;
use crate::session::{Control, RunOptions};
use crate::test_run::{Located, SavFiles, TestFailure, TestOutcome, locate};
use crate::trail::{Env, Frame, Wait};
use crate::value::Val;

/// Why a test statement ended the test.
enum Halt {
    Fail(String),
    Stop(RunError),
    Interrupted,
}

/// The host's guard across a test run: asked after every tick, a stop
/// taking effect before the next tick, in whichever test it falls, so a
/// stop after the run's last tick ends nothing (review rv72).
pub(crate) struct Guard<'f> {
    ask: &'f mut dyn FnMut() -> Control,
    stopped: bool,
}

impl<'f> Guard<'f> {
    pub fn new(ask: &'f mut dyn FnMut() -> Control) -> Self {
        Guard {
            ask,
            stopped: false,
        }
    }
}

/// A condition's truth, and the sides it evaluated with their values.
struct Judged<'a> {
    holds: bool,
    sides: Vec<(&'a Expr, Val)>,
}

/// One test's run: the interpreter, the buttons the test holds, the
/// ROM-only statements it passed over, and the host's guard.
pub(crate) struct Harness<'g, 'f, 'a> {
    checked: &'a Checked<'a>,
    interp: Interp<'a>,
    step_budget: u32,
    held: BTreeSet<Button>,
    rom_only: Vec<Located>,
    /// The ticks run, across a `power_cycle`.
    pub ticks: u32,
    guard: &'g mut Guard<'f>,
    /// The machine running beside the interpreter, while it runs.
    rom: Option<&'g mut dyn Companion>,
    /// How the companion's run ended, once it did.
    pub rom_end: Option<RomOutcome>,
    /// The host's reader of `sav` files.
    files: &'g dyn SavFiles,
}

impl<'g, 'f, 'a> Harness<'g, 'f, 'a> {
    pub fn new(
        checked: &'a Checked<'a>,
        interp: Interp<'a>,
        step_budget: u32,
        guard: &'g mut Guard<'f>,
        files: &'g dyn SavFiles,
    ) -> Self {
        Harness {
            files,
            checked,
            interp,
            step_budget,
            held: BTreeSet::new(),
            rom_only: Vec::new(),
            ticks: 0,
            guard,
            rom: None,
            rom_end: None,
        }
    }

    /// Runs `rom` beside the interpreter from here on (companion.rs).
    pub fn with_companion(&mut self, rom: &'g mut dyn Companion) {
        self.rom = Some(rom);
    }

    /// How the companion's run ended: its stop, or agreement to the end of
    /// a test it ran whole; None when none ran.
    pub fn finish_rom(&mut self) -> Option<RomOutcome> {
        // The screen as the test leaves it, which the ROM's tiles must
        // draw as the interpreter's art does (companion.rs ▸ look).
        if let Some(rom) = self.rom.as_deref_mut() {
            let world = &self.interp.world;
            // Each cell as it is drawn: an animated base shows the frame
            // its tile data holds (animtiles.rs).
            // A seamless change's tiles still streaming are not yet the
            // art's, so none is held to it until the change has landed.
            let loading = world.change.is_some_and(|c| c.loading());
            let cells = crate::observe::screen_cells(&self.interp.model, world, &[])
                .into_iter()
                .filter(|_| !loading)
                .map(|(a, c)| (a, c.map(|c| world.screen.drawn(c))))
                .collect();
            if let Err(end) = rom.look(self.ticks, cells) {
                rom.end();
                self.rom = None;
                self.rom_end = Some(end);
            }
        }
        if let Some(rom) = self.rom.take() {
            let end = rom.finish();
            rom.end();
            return Some(end.err().unwrap_or(RomOutcome::Agreed));
        }
        self.rom_end.take()
    }

    /// Hands the companion what the test read that the record does not
    /// carry; the first it cannot match ends its run.
    fn forward(&mut self, list: Vec<Observation>) {
        let Some(rom) = self.rom.as_deref_mut() else {
            return;
        };
        for o in list {
            if let Err(end) = rom.observe(self.ticks, o) {
                rom.end();
                self.rom = None;
                self.rom_end = Some(end);
                return;
            }
        }
    }

    /// Runs `f` logging what it reads for the companion, then hands that
    /// on (observe.rs).
    fn observing<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        if self.rom.is_none() {
            return f(self);
        }
        self.interp.world.observed = Some(Vec::new());
        let out = f(self);
        let list = self.interp.world.observed.take().unwrap_or_default();
        self.forward(list);
        out
    }

    /// A ROM-only statement beside a companion, which judges it there.
    fn rom_judged(&mut self, st: &'a Stmt, o: Observation) -> Result<(), Halt> {
        self.forward(vec![o]);
        self.rom_only(st)
    }

    /// `expect lag OP v` beside a companion: `v` read now, the ROM's
    /// measurement compared with it there (observe.rs ▸ measure_form;
    /// rom_reads.rs refuses any other form before the test runs).
    fn measure(&mut self, st: &'a Stmt, cond: &'a Expr, env: &mut Env) -> Result<(), Halt> {
        let Some((which, cmp, other, measure_left)) = crate::observe::measure_form(cond) else {
            return self.rom_only(st);
        };
        let at = self.text(other);
        let v = self.eval(other, env)?.int(at);
        let other = v.map_err(|f| Halt::Stop(self.between(f)))?;
        let o = Observation::Measure {
            at: locate(self.checked, &st.origin),
            text: self.text(cond).to_owned(),
            which,
            cmp,
            other,
            measure_left,
        };
        self.rom_judged(st, o)
    }

    /// The test's run's warnings so far, a power cycle's included.
    pub fn warnings(&self) -> &crate::warn::Warnings {
        &self.interp.world.warnings
    }

    /// The test's statements run as the scene's, outside any trail.
    fn exec(&mut self) -> Exec<'_, 'a> {
        Exec {
            model: &self.interp.model,
            world: &mut self.interp.world,
            owner: OwnerId::Scene,
            label: None,
            running: Running::Body,
            tear: crate::trail::Opted::default(),
        }
    }

    fn text(&self, e: &Expr) -> &'a str {
        crate::model::origin_text(&self.checked.program, &e.origin)
    }

    /// A fresh step budget for the test's own statements: a tick's steps
    /// are its own (rulings ▸ Seventy-third round 9).
    fn fresh(&mut self) {
        self.interp.world.steps = 0;
    }

    /// A fault in the test's own statements, which run between ticks, as
    /// the run's error: the next tick, `world.ticks`, has not run yet.
    fn between(&self, f: Fault) -> RunError {
        let tick = self.interp.world.ticks;
        match f {
            Fault::Limit(Limit::StepBudget, at) => RunError::Limit {
                tick,
                limit: Limit::TestStepBudget,
                at,
            },
            Fault::Check(check) => RunError::TestDebug { tick, check },
            f => f.at_tick(tick),
        }
    }

    /// Runs the test's body to its end or to the statement that ends it.
    pub fn body(&mut self, block: &'a [Stmt]) -> TestOutcome {
        let mut frames = vec![Frame::block(block, 0)];
        let mut env = Env { slots: Vec::new() };
        loop {
            self.fresh();
            let st = match self.exec().run(&mut frames, &mut env, 0) {
                Ok(Outcome::Done) if self.rom_only.is_empty() => return TestOutcome::Passed,
                Ok(Outcome::Done) => {
                    return TestOutcome::RomOnly(std::mem::take(&mut self.rom_only));
                }
                Ok(Outcome::Waiting(Wait::Harness(st))) => st,
                Ok(_) => {
                    let u = Unsupported::new("a test body that waits or leaves its block", "");
                    return TestOutcome::Stopped {
                        at: None,
                        error: u.into(),
                    };
                }
                Err(f) => {
                    let at = last_statement(&frames).map(|s| locate(self.checked, &s.origin));
                    return TestOutcome::Stopped {
                        at,
                        error: self.between(f),
                    };
                }
            };
            let StmtKind::Test(ts) = &st.kind else {
                unreachable!("only a test statement waits for the harness")
            };
            let at = || locate(self.checked, &st.origin);
            self.fresh();
            match self.statement(st, ts, &mut env) {
                Ok(()) => {}
                Err(Halt::Fail(message)) => {
                    return TestOutcome::Failed(TestFailure { at: at(), message });
                }
                Err(Halt::Stop(error)) => {
                    return TestOutcome::Stopped {
                        at: Some(at()),
                        error,
                    };
                }
                Err(Halt::Interrupted) => return TestOutcome::Interrupted,
            }
        }
    }

    /// A statement whose condition reads what only the ROM measures is
    /// passed over and listed, whatever statement holds the condition
    /// (07 ▸ `ldh test`; review rv72).
    fn rom_only(&mut self, st: &'a Stmt) -> Result<(), Halt> {
        self.rom_only.push(locate(self.checked, &st.origin));
        Ok(())
    }

    fn statement(&mut self, st: &'a Stmt, ts: &'a TestStmt, env: &mut Env) -> Result<(), Halt> {
        match ts {
            TestStmt::Set { place, value } => self.set(st, place, value, env),
            TestStmt::Press(buttons) => {
                self.held.extend(buttons.iter().copied());
                self.tick()?;
                for b in buttons {
                    self.held.remove(b);
                }
                Ok(())
            }
            TestStmt::Release(b) => {
                self.held.remove(b);
                Ok(())
            }
            TestStmt::HoldFor { button, frames } => {
                let n = self.count(frames, env)?;
                self.held.insert(*button);
                self.ticks_of(n)?;
                self.held.remove(button);
                Ok(())
            }
            // Passed over, it runs no tick; the button is held from here
            // on, as the statement holds it until a `release`.
            TestStmt::HoldUntil { button, cond, .. } if reads_rom_only(cond) => {
                self.held.insert(*button);
                self.rom_only(st)
            }
            TestStmt::HoldUntil {
                button,
                cond,
                within,
            } => {
                let n = self.count(within, env)?;
                self.held.insert(*button);
                self.within(cond, n, env, false)
            }
            TestStmt::Tick(frames) => {
                let n = self.count(frames, env)?;
                self.ticks_of(n)
            }
            TestStmt::Expect(cond) if reads_rom_only(cond) && self.rom.is_some() => {
                self.measure(st, cond, env)
            }
            TestStmt::Expect(cond) | TestStmt::ExpectWithin { cond, .. }
                if reads_rom_only(cond) =>
            {
                self.rom_only(st)
            }
            TestStmt::Expect(cond) => {
                let j = self.judge(cond, env)?;
                if j.holds {
                    return Ok(());
                }
                let sides = sides(&self.interp.model, &self.interp.world, &j.sides);
                Err(Halt::Fail(format!("{} is false{sides}", self.text(cond))))
            }
            TestStmt::ExpectWithin { frames, cond } => {
                let n = self.count(frames, env)?;
                self.within(cond, n, env, true)
            }
            TestStmt::Screen { masks, .. } if self.rom.is_some() => {
                let cells =
                    crate::observe::screen_cells(&self.interp.model, &self.interp.world, masks);
                let at = locate(self.checked, &st.origin);
                let mut owned: Vec<(u16, [u8; 8])> = (cells.iter())
                    .filter_map(|(_, c)| match c {
                        Some(crate::screen::Cell::Owned(n)) => {
                            Some((*n, self.interp.world.screen.owned(*n)))
                        }
                        _ => None,
                    })
                    .collect();
                owned.sort_unstable();
                owned.dedup();
                self.rom_judged(st, Observation::Screen { at, cells, owned })
            }
            TestStmt::Screen { .. } => self.rom_only(st),
            TestStmt::Seed(n) => {
                // The checker refuses `seed 0` (D-RNG-SEED-ZERO).
                let stream = RandStream::new(*n).map_err(|_| {
                    Halt::Stop(Unsupported::new("`seed 0`, which ldh check refuses", "").into())
                })?;
                self.interp.world.rng[0] = stream;
                Ok(())
            }
            TestStmt::Sav(path) => self.sav(st, path),
            TestStmt::PowerCycle => {
                // Power-on in the start scene, whatever scene the test
                // began in. Only the save memory survives, there before
                // power-on as a battery keeps it; the buttons the test
                // holds stay held, as a power cycle lifts no finger (07 ▸
                // `ldh test`).
                let start = RunOptions {
                    step_budget: self.step_budget,
                    ..RunOptions::default()
                };
                let mut next = Interp::ready(self.checked, &start).map_err(Halt::Stop)?;
                next.world.sram = std::mem::take(&mut self.interp.world.sram);
                // A reference a `saved` var kept names an actor that ended
                // at power-off, so the count of scene starts goes on.
                next.world.epoch = self.interp.world.epoch;
                // The warnings so far are the run's, not the machine's: a
                // copy, so a power-on that stops keeps them.
                next.world.warnings = self.interp.world.warnings.clone();
                // The host's placement and the record's shape are the
                // run's, as test_run.rs set them on the first machine.
                let placement = std::mem::take(&mut self.interp.world.placement);
                let shape = std::mem::take(&mut self.interp.world.shape);
                self.interp = next.power_on().map_err(Halt::Stop)?;
                self.interp.set_placement(placement);
                self.interp.set_shape(shape);
                if let Some(rom) = self.rom.as_deref_mut() {
                    let power_on = self.interp.record();
                    if let Err(end) = rom.power_cycle(&power_on) {
                        rom.end();
                        self.rom = None;
                        self.rom_end = Some(end);
                    }
                }
                Ok(())
            }
        }
    }

    /// `sav "path"`: the save memory from here on is the file's bytes,
    /// read by the host from the file the statement is written in, and
    /// the companion's save RAM with it. A file the host cannot read, one
    /// whose size is not the game's save RAM's, and a game with no save
    /// RAM stop the test, reaching no companion.
    fn sav(&mut self, st: &'a Stmt, path: &str) -> Result<(), Halt> {
        let stop = |problem| {
            Halt::Stop(RunError::Sav {
                path: path.to_owned(),
                problem,
            })
        };
        let sram = (self.interp.model.typed.game.as_ref())
            .and_then(|g| g.sram)
            .ok_or_else(|| stop(SavProblem::NoSaveRam))?;
        let file = locate(self.checked, &st.origin).file;
        let bytes =
            (self.files.read(&file, path)).map_err(|why| stop(SavProblem::Unreadable(why)))?;
        if bytes.len() != sram as usize {
            return Err(stop(SavProblem::Size {
                bytes: bytes.len(),
                sram,
            }));
        }
        if let Some(rom) = self.rom.as_deref_mut()
            && let Err(end) = rom.load_battery(&bytes)
        {
            rom.end();
            self.rom = None;
            self.rom_end = Some(end);
        }
        self.interp.world.sram.load(bytes, sram);
        Ok(())
    }

    fn set(
        &mut self,
        st: &'a Stmt,
        place: &'a ldh_ir::ast::Place,
        value: &'a Expr,
        env: &mut Env,
    ) -> Result<(), Halt> {
        let at = crate::model::origin_text(&self.checked.program, &st.origin);
        let wrote = self.observing(|h| {
            let mut exec = h.exec();
            exec.typed_place(place, env, 0).and_then(|p| {
                let v = exec.value(value, env, 0)?;
                exec.write(&p, v, env, at)
            })
        });
        wrote.map_err(|f| Halt::Stop(self.between(f)))
    }

    /// Up to `n` ticks until `cond` holds after one, testing it first when
    /// `now` (`expect within`), or the failure saying it never did, with
    /// the sides as its last test read them.
    fn within(&mut self, cond: &'a Expr, n: u32, env: &mut Env, now: bool) -> Result<(), Halt> {
        let mut last = None;
        if now {
            let j = self.judge(cond, env)?;
            if j.holds {
                return Ok(());
            }
            last = Some(j);
        }
        for _ in 0..n {
            self.tick()?;
            self.fresh();
            let j = self.judge(cond, env)?;
            if j.holds {
                return Ok(());
            }
            last = Some(j);
        }
        let read = last.map(|j| j.sides).unwrap_or_default();
        let sides = sides(&self.interp.model, &self.interp.world, &read);
        let s = if n == 1 { "" } else { "s" };
        Err(Halt::Fail(format!(
            "{} is still false after {n} tick{s}{sides}",
            self.text(cond)
        )))
    }

    fn ticks_of(&mut self, n: u32) -> Result<(), Halt> {
        for _ in 0..n {
            self.tick()?;
        }
        Ok(())
    }

    /// One tick with the held set, unless the host's guard stopped the run
    /// after the tick before; then the guard is asked.
    fn tick(&mut self) -> Result<(), Halt> {
        if self.guard.stopped {
            return Err(Halt::Interrupted);
        }
        let held: Vec<Button> = self.held.iter().copied().collect();
        // The test's key script is refused as `--keys` is, at the tick that
        // would hold the pair (D-KEYS-OPPOSING); no tick runs, on the ROM
        // either.
        if let Some(&(a, b)) = ldh_ir::opposing_pairs(&held).first() {
            let tick = self.ticks;
            return Err(Halt::Stop(RunError::KeysOpposing { tick, a, b }));
        }
        let before = self.rom.is_some().then(|| self.interp.record());
        self.interp.tick(&held).map_err(Halt::Stop)?;
        self.ticks += 1;
        if let (Some(rom), Some(before)) = (self.rom.as_deref_mut(), before) {
            let after = self.interp.record();
            if let Err(end) = rom.tick(&held, &before, &after) {
                rom.end();
                self.rom = None;
                self.rom_end = Some(end);
            }
        }
        self.guard.stopped = (self.guard.ask)() == Control::Stop;
        Ok(())
    }

    fn eval(&mut self, e: &'a Expr, env: &mut Env) -> Result<Val, Halt> {
        let v = self.observing(|h| h.exec().value(e, env, 0));
        v.map_err(|f| Halt::Stop(self.between(f)))
    }

    /// `cond`'s truth, each part evaluated once: for a binary condition,
    /// its sides as the operator evaluated them, a short-circuited one
    /// left out.
    fn judge(&mut self, cond: &'a Expr, env: &mut Env) -> Result<Judged<'a>, Halt> {
        let (v, sides) = match &cond.kind {
            ExprKind::Binary { lhs, rhs, .. } => {
                let got = self.observing(|h| h.exec().binary_sides(cond, env, 0));
                let (v, l, r) = got.map_err(|f| Halt::Stop(self.between(f)))?;
                let mut sides = vec![(&**lhs, l)];
                sides.extend(r.map(|r| (&**rhs, r)));
                (v, sides)
            }
            _ => (self.eval(cond, env)?, Vec::new()),
        };
        let holds = v
            .truth(self.text(cond))
            .map_err(|f| Halt::Stop(self.between(f)))?;
        Ok(Judged { holds, sides })
    }

    /// A frame count, never negative.
    fn count(&mut self, e: &'a Expr, env: &mut Env) -> Result<u32, Halt> {
        let at = self.text(e);
        let n = self.eval(e, env)?.int(at);
        let n = n.map_err(|f| Halt::Stop(self.between(f)))?;
        u32::try_from(n).map_err(|_| {
            Halt::Stop(Unsupported::new("a frame count that is negative or past u32", at).into())
        })
    }
}

/// The statement a run stopped in: the last one begun in the innermost
/// block.
fn last_statement<'a>(frames: &[Frame<'a>]) -> Option<&'a Stmt> {
    frames.iter().rev().find_map(|f| match f {
        Frame::Block { stmts, next, .. } => stmts.get(next.checked_sub(1)?),
        _ => None,
    })
}
