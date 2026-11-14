//! One test's run (07 ▸ `ldh test`): its plain statements (`let`, a call)
//! run as a proc body runs, and each test statement, which reaches the
//! harness as a [`Wait::Harness`], is carried out between ticks. The
//! statements mean what spike S2's driver made them mean
//! (`spikes/s2/plat_tests.py`): `press` is one tick with the buttons held,
//! `hold b for n` n ticks then lets go, `hold b until c within n` keeps b
//! held until a `release`, `expect within n` tests now and after each of n
//! ticks, and `set` writes between ticks.

use std::collections::BTreeSet;

use ldh_check::Checked;
use ldh_ir::Button;
use ldh_ir::ast::{BuiltinValue, Expr, ExprKind, Name, Stmt, StmtKind, TestStmt, Type};
use ldh_tables::RandStream;

use crate::Interp;
use crate::error::{RunError, Unsupported};
use crate::exec::{Exec, Outcome, Running};
use crate::memory::OwnerId;
use crate::session::{Control, RunOptions};
use crate::test_run::{Located, TestFailure, TestOutcome, locate};
use crate::trail::{Env, Frame, Wait};
use crate::value::Val;

/// Why a test statement ended the test.
enum Halt {
    Fail(String),
    Stop(RunError),
    Interrupted,
}

/// One test's run: the interpreter, the buttons the test holds, the
/// ROM-only statements it passed over, and the host's guard.
pub(crate) struct Harness<'g, 'a> {
    checked: &'a Checked<'a>,
    interp: Interp<'a>,
    step_budget: u32,
    held: BTreeSet<Button>,
    rom_only: Vec<Located>,
    /// The ticks run, across a `power_cycle`.
    pub ticks: u32,
    guard: &'g mut dyn FnMut() -> Control,
}

impl<'g, 'a> Harness<'g, 'a> {
    pub fn new(
        checked: &'a Checked<'a>,
        interp: Interp<'a>,
        step_budget: u32,
        guard: &'g mut dyn FnMut() -> Control,
    ) -> Self {
        Harness {
            checked,
            interp,
            step_budget,
            held: BTreeSet::new(),
            rom_only: Vec::new(),
            ticks: 0,
            guard,
        }
    }

    /// The test's statements run as the scene's, outside any trail.
    fn exec(&mut self) -> Exec<'_, 'a> {
        Exec {
            model: &self.interp.model,
            world: &mut self.interp.world,
            owner: OwnerId::Scene,
            label: None,
            running: Running::Body,
        }
    }

    fn text(&self, e: &Expr) -> &'a str {
        crate::model::origin_text(&self.checked.program, &e.origin)
    }

    /// Runs the test's body to its end or to the statement that ends it.
    pub fn body(&mut self, block: &'a [Stmt]) -> TestOutcome {
        let mut frames = vec![Frame::block(block, 0)];
        let mut env = Env { slots: Vec::new() };
        loop {
            let tick = self.interp.world.ticks;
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
                        error: f.at_tick(tick),
                    };
                }
            };
            let StmtKind::Test(ts) = &st.kind else {
                unreachable!("only a test statement waits for the harness")
            };
            let at = || locate(self.checked, &st.origin);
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
            TestStmt::Expect(cond) if reads_rom_only(cond) => {
                self.rom_only.push(locate(self.checked, &st.origin));
                Ok(())
            }
            TestStmt::Expect(cond) => {
                if self.truth(cond, env)? {
                    return Ok(());
                }
                let sides = self.sides(cond, env)?;
                Err(Halt::Fail(format!("{} is false{sides}", self.text(cond))))
            }
            TestStmt::ExpectWithin { frames, cond } => {
                let n = self.count(frames, env)?;
                self.within(cond, n, env, true)
            }
            TestStmt::Screen { .. } => {
                self.rom_only.push(locate(self.checked, &st.origin));
                Ok(())
            }
            TestStmt::Seed(n) => {
                // The checker refuses `seed 0` (D-RNG-SEED-ZERO).
                let stream = RandStream::new(*n).map_err(|_| {
                    Halt::Stop(Unsupported::new("`seed 0`, which ldh check refuses", "").into())
                })?;
                self.interp.world.rng[0] = stream;
                Ok(())
            }
            TestStmt::Sav(_) => Err(Halt::Stop(
                Unsupported::new("`sav`, a battery save (no save memory)", "").into(),
            )),
            TestStmt::PowerCycle => {
                // Power-on in the start scene, whatever scene the test
                // began in. The interpreter keeps no save memory yet, so
                // nothing survives.
                let start = RunOptions {
                    step_budget: self.step_budget,
                    ..RunOptions::default()
                };
                self.interp = Interp::start(self.checked, &start).map_err(Halt::Stop)?;
                Ok(())
            }
        }
    }

    fn set(
        &mut self,
        st: &'a Stmt,
        place: &'a ldh_ir::ast::Place,
        value: &'a Expr,
        env: &mut Env,
    ) -> Result<(), Halt> {
        let tick = self.interp.world.ticks;
        let at = crate::model::origin_text(&self.checked.program, &st.origin);
        let mut exec = self.exec();
        let wrote = exec.typed_place(place, env, 0).and_then(|p| {
            let v = exec.value(value, env, 0)?;
            exec.write(&p, v, env, at)
        });
        wrote.map_err(|f| Halt::Stop(f.at_tick(tick)))
    }

    /// Up to `n` ticks until `cond` holds after one, testing it first when
    /// `now` (`expect within`), or the failure saying it never did.
    fn within(&mut self, cond: &'a Expr, n: u32, env: &mut Env, now: bool) -> Result<(), Halt> {
        if now && self.truth(cond, env)? {
            return Ok(());
        }
        for _ in 0..n {
            self.tick()?;
            if self.truth(cond, env)? {
                return Ok(());
            }
        }
        let sides = self.sides(cond, env)?;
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

    /// One tick with the held set, then the host's guard.
    fn tick(&mut self) -> Result<(), Halt> {
        let held: Vec<Button> = self.held.iter().copied().collect();
        self.interp.tick(&held).map_err(Halt::Stop)?;
        self.ticks += 1;
        match (self.guard)() {
            Control::Go => Ok(()),
            Control::Stop => Err(Halt::Interrupted),
        }
    }

    fn eval(&mut self, e: &'a Expr, env: &mut Env) -> Result<Val, Halt> {
        let tick = self.interp.world.ticks;
        self.exec()
            .value(e, env, 0)
            .map_err(|f| Halt::Stop(f.at_tick(tick)))
    }

    fn truth(&mut self, e: &'a Expr, env: &mut Env) -> Result<bool, Halt> {
        let tick = self.interp.world.ticks;
        let v = self.eval(e, env)?;
        v.truth(self.text(e))
            .map_err(|f| Halt::Stop(f.at_tick(tick)))
    }

    /// A frame count, never negative.
    fn count(&mut self, e: &'a Expr, env: &mut Env) -> Result<u32, Halt> {
        let tick = self.interp.world.ticks;
        let at = self.text(e);
        let n = self
            .eval(e, env)?
            .int(at)
            .map_err(|f| Halt::Stop(f.at_tick(tick)))?;
        u32::try_from(n).map_err(|_| {
            Halt::Stop(Unsupported::new("a frame count that is negative or past u32", at).into())
        })
    }

    /// `: lhs is 15, rhs is 3` for a binary condition, each side's value
    /// now; a side whose text is its value (a literal) is left out.
    fn sides(&mut self, cond: &'a Expr, env: &mut Env) -> Result<String, Halt> {
        let ExprKind::Binary { lhs, rhs, .. } = &cond.kind else {
            return Ok(String::new());
        };
        let mut parts = Vec::new();
        for side in [lhs, rhs] {
            let v = self.eval(side, env)?;
            let (text, shown) = (self.text(side), self.show(&v, &side.ty));
            if shown != text {
                parts.push(format!("{text} is {shown}"));
            }
        }
        Ok(if parts.is_empty() {
            String::new()
        } else {
            format!(": {}", parts.join(", "))
        })
    }

    /// A value as the source writes it.
    fn show(&self, v: &Val, ty: &Type) -> String {
        let model = &self.interp.model;
        match (v, ty) {
            (Val::Num(n), Type::Enum(id)) => {
                let e = &model.typed.enums[id.index()];
                match e.members.get(n.raw() as usize) {
                    Some(m) => format!("{}.{m}", e.name),
                    None => n.raw().to_string(),
                }
            }
            (Val::Num(n), _) => crate::report::value(*n),
            (Val::Vec2(x, y), _) => format!(
                "({}, {})",
                crate::report::value(*x),
                crate::report::value(*y)
            ),
            (Val::Actor(None), _) => "none".to_owned(),
            (Val::Actor(Some(r)), _) => {
                let kind = model.kinds[model.groups[r.group].kind].name;
                format!("{kind}[{}]", r.slot)
            }
            (Val::Array(xs), Type::Array(elem, _)) => {
                let items: Vec<String> = xs.iter().map(|x| self.show(x, elem)).collect();
                format!("[{}]", items.join(", "))
            }
            _ => "a value".to_owned(),
        }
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

/// Whether `e` reads `lag` or `tear`, the ROM's own measurements, which
/// the interpreter has no timing model for (07 ▸ `ldh test`).
fn reads_rom_only(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(Name::Builtin(BuiltinValue::Lag | BuiltinValue::Tear)) => true,
        ExprKind::Binary { lhs, rhs, .. } => reads_rom_only(lhs) || reads_rom_only(rhs),
        ExprKind::Unary { operand, .. } => reads_rom_only(operand),
        ExprKind::Convert { value, .. } => reads_rom_only(value),
        _ => false,
    }
}
