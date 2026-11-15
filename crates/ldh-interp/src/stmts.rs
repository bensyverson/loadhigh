//! Statements from the typed AST (design part 12 ▸ The typed AST): what
//! each one does when its trail reaches it (04 ▸ 3, 04 ▸ 4). The
//! desugarer's rewrites arrive as plain statements: `x op= e` is `x = x op
//! e`, any index or effectful right side first in a hidden local; `loop`
//! is `while true`; `let P = e else { … }` is a `guard`. The statements
//! that wait or move control between trails are in control.rs.

use ldh_ir::ast::{self, Binder, Call, Callee, Clause, Expr, PatternKind, Stmt, StmtKind, Sugar};

use crate::error::{Fault, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::{Env, Frame, Key, Stmts};
use crate::value::Val;

/// Whether `s` is part of an assignment's rewrite: the hidden locals of
/// `x op= e` and of an effectful right side, and a write through a chain.
fn of_an_assignment(s: &Stmt) -> bool {
    matches!(
        s.origin.sugar,
        Some(Sugar::CompoundAssign | Sugar::EffectfulRight | Sugar::ChainWrite)
    )
}

/// The statement tag the trace's `at` names a resume point by: the S2
/// prototype's statement kinds (`spikes/s2/interp.py` ▸ `stmt`), which the
/// frozen traces hold, for the statement as written: every statement of
/// an assignment's rewrite is the assignment's `set`, `loop` is not
/// `while`, and `let … else` is not `guard`.
pub fn stmt_label(s: &Stmt) -> &'static str {
    use StmtKind as S;
    use ast::WaitFor as W;
    match &s.kind {
        _ if of_an_assignment(s) => "set",
        S::Let { .. } | S::Destructure { .. } => "let",
        S::Assign { .. } => "set",
        S::Call(_) => "pcall",
        S::If { .. } => "if",
        S::Guard { .. } if s.origin.sugar == Some(Sugar::LetElse) => "let",
        S::Guard { .. } => "guard",
        S::Match { .. } => "match",
        S::While { .. } if s.origin.sugar == Some(Sugar::Loop) => "loop",
        S::While { .. } => "while",
        S::Repeat { .. } => "repeat",
        S::For { .. } => "for",
        S::Error => "error",
        S::Break => "break",
        S::Continue => "continue",
        S::Return(_) => "return",
        S::Spawn { .. } => "spawn",
        S::Kill(_) => "kill",
        S::Goto { .. } => "goto",
        S::Emit { .. } => "emit",
        S::Wait(W::Frames(_)) => "wait",
        S::Wait(W::Until(_)) => "until",
        S::Wait(W::Press(_)) => "press",
        S::Wait(W::Release(_)) => "release",
        S::Wait(W::Yield) => "yield",
        S::Race { .. } => "race",
        S::Par { .. } => "par",
        S::Suspend { .. } => "suspend",
        S::Cut { .. } => "cut",
        S::Play(_) => "play",
        S::Music(_) => "music",
        S::Anim(_) => "anim",
        S::Text(_) => "text",
        S::Await(_) => "await",
        S::AllowTear(_) => "allow",
        S::Test(_) => "test",
    }
}

/// The error for a test's own statement met outside a `test` body, which
/// only the test runner carries out.
pub(crate) fn test_outside_a_test(at: &str) -> Fault {
    Unsupported::new("a test statement outside a test", at).into()
}

/// The error for a statement the interpreter does not run yet.
pub(crate) fn not_yet(at: &str) -> Fault {
    Unsupported::new("this statement", at).into()
}

impl<'a> Exec<'_, 'a> {
    /// Runs one statement. Every arm only forwards to a helper: `stmt` is
    /// on every recursion through statements (a call's body, an `emit`'s
    /// handler), so its own frame is part of each level's cost (depth.rs).
    pub(crate) fn stmt(&mut self, st: &'a Stmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        match &st.kind {
            StmtKind::Assign { place, value } => self.assign(st, place, value, env, base),
            StmtKind::Let { binder, value } => self.let_stmt(*binder, value, env, base),
            StmtKind::Call(c) => self.call_stmt(st, c, env, base),
            StmtKind::If { .. } | StmtKind::Guard { .. } => self.clause_stmt(st, env, base),
            StmtKind::For { source, body } => self.for_loop(st, source, body, env, base),
            StmtKind::Spawn { spawn, otherwise } => {
                self.spawn_stmt(st, spawn, otherwise.as_deref(), env, base)
            }
            _ => self.other_stmt(st, env, base),
        }
    }

    #[inline(never)]
    fn assign(
        &mut self,
        st: &'a Stmt,
        place: &'a ast::Place,
        value: &'a Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        if let Some(w) = self.awaited(value) {
            return self.await_into(place, w, env, base, at);
        }
        let p = self.typed_place(place, env, base)?;
        let v = self.value(value, env, base)?;
        self.write(&p, v, env, at)?;
        Ok(Flow::Next)
    }

    /// `let` or `var` of one binder, a hidden local included: the value is
    /// of the local's type already (the typed AST fitted it there).
    #[inline(never)]
    fn let_stmt(&mut self, b: Binder, value: &'a Expr, env: &mut Env, base: usize) -> R<Flow<'a>> {
        if let Some(w) = self.awaited(value) {
            let end = crate::task::TaskEnd::Bind(Key::Local(b.slot));
            return self.await_stmt(w, end, env, base, self.text(&value.origin));
        }
        let v = self.value(value, env, base)?;
        env.push(Key::Local(b.slot), v);
        Ok(Flow::Next)
    }

    /// A destructuring `let`: every value in order, in the scope before
    /// the statement, then every binder (part 12 Revision 1, F2).
    #[inline(never)]
    fn destructure(
        &mut self,
        bindings: &'a [(Binder, Expr)],
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let mut vals = Vec::with_capacity(bindings.len());
        for (_, e) in bindings {
            vals.push(self.value(e, env, base)?);
        }
        for ((b, _), v) in bindings.iter().zip(vals) {
            env.push(Key::Local(b.slot), v);
        }
        Ok(Flow::Next)
    }

    /// A `fn` or `proc` called as a statement, weighed as a call in an
    /// expression is (depth.rs).
    #[inline(never)]
    fn call_stmt(&mut self, st: &'a Stmt, c: &'a Call, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        let id = match c.callee {
            Callee::Fn(id) | Callee::Proc(id) => id,
            Callee::Builtin(b) => return self.builtin_stmt(b, c, env, base, at),
            _ => {
                return Err(Unsupported::new("a call statement of a ring", at).into());
            }
        };
        self.deeper(crate::depth::CALL_WEIGHT, at)?;
        let out = self.typed_call(c, id, env, base, at);
        self.shallower(crate::depth::CALL_WEIGHT);
        Ok(match out? {
            crate::call::Called::Value(_) => Flow::Next,
            crate::call::Called::Stopped => Flow::Stop,
        })
    }

    /// `if` or `guard`: its clauses left to right, each seeing the binders
    /// of those before it, stopping at the first that fails (rulings ▸
    /// Forty-seventh round 8 to 10). An `if`'s binders live in its block; a
    /// `guard`'s to the end of the block around it, and its `else` block
    /// leaves that block (the checker's), through any `race` or `par`
    /// `finally` on the way, as any exit does (race.rs).
    #[inline(never)]
    fn clause_stmt(&mut self, st: &'a Stmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        // A write through a chain is an `if let` per link (part 12 ▸ The
        // sugar table), leaf 8vsKcW's to run.
        if st.origin.sugar == Some(Sugar::ChainWrite) {
            return Err(Unsupported::new(crate::error::OPTIONAL_CHAIN, at).into());
        }
        let start = env.slots.len();
        let (clauses, then, otherwise): (_, Option<Stmts<'a>>, Option<Stmts<'a>>) = match &st.kind {
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => (clauses, Some(then), otherwise.as_deref()),
            StmtKind::Guard { clauses, otherwise } => (clauses, None, Some(otherwise)),
            _ => unreachable!("clause_stmt takes an if or a guard"),
        };
        if self.clauses(clauses, env, base, at)? {
            return Ok(match then {
                Some(b) => Flow::Push(Frame::block(b, start)),
                None => Flow::Next,
            });
        }
        env.slots.truncate(start);
        Ok(match otherwise {
            Some(b) => Flow::Push(Frame::block(b, start)),
            None => Flow::Next,
        })
    }

    /// Whether every clause holds, binding each `let` clause's binders as
    /// it is reached.
    fn clauses(&mut self, cs: &'a [Clause], env: &mut Env, base: usize, at: &str) -> R<bool> {
        for c in cs {
            let holds = match c {
                Clause::Test(e) => self.value(e, env, base)?.truth(at)?,
                Clause::Let { pattern, value } => {
                    let v = self.value(value, env, base)?;
                    self.unwrap_into(pattern, v, env, at)?
                }
            };
            if !holds {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `let P = v` against an optional `v`: false for `none` (a reference
    /// to a freed or reused slot reads as `none`), else `P` matched against
    /// the value. Only a reference has a `none` the interpreter holds; a
    /// value of any other optional type is one a `some` made, present.
    fn unwrap_into(&self, p: &'a ast::Pattern, v: Val, env: &mut Env, at: &str) -> R<bool> {
        if let Val::Actor(r) = v
            && self.world.present(r)?.is_none()
        {
            return Ok(false);
        }
        match &p.kind {
            PatternKind::Wild => {}
            PatternKind::Bind(b) => env.push(Key::Local(b.slot), v),
            // `if let .Pick(i) = c`: a `Choice` (or union) value, matched
            // as a `match` arm's pattern is.
            PatternKind::Variant { .. } => return self.pattern(p, &v, env, at),
            _ => {
                return Err(
                    Unsupported::new("a `let` clause pattern other than a name", at).into(),
                );
            }
        }
        Ok(true)
    }

    #[inline(never)]
    fn spawn_stmt(
        &mut self,
        st: &'a Stmt,
        s: &'a ast::Spawn,
        otherwise: Option<Stmts<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        let r = self.spawn(s, env, base, at)?;
        Ok(match (r, otherwise) {
            (None, Some(b)) => Flow::Push(Frame::block(b, env.slots.len())),
            _ => Flow::Next,
        })
    }

    /// `while`, `repeat`, `break`, `continue`, `return`, a destructuring
    /// `let`, and the statements in control.rs.
    #[inline(never)]
    fn other_stmt(&mut self, st: &'a Stmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        match &st.kind {
            StmtKind::While { cond, max, body } => {
                self.while_stmt(st, cond, max.as_ref(), body, env, base)
            }
            StmtKind::Repeat { count, body } => self.repeat_stmt(st, count, body, env, base),
            StmtKind::Break => Ok(Flow::Break),
            StmtKind::Continue => Ok(Flow::Continue),
            StmtKind::Return(e) => self.return_stmt(e.as_ref(), env, base),
            StmtKind::Destructure { bindings } => self.destructure(bindings, env, base),
            _ => self.control_stmt(st, env, base),
        }
    }

    fn while_stmt(
        &mut self,
        st: &'a Stmt,
        cond: &'a Expr,
        max: Option<&'a Expr>,
        body: Stmts<'a>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        Ok(Flow::Push(Frame::While {
            cond,
            max: match max {
                Some(e) => Some(self.value(e, env, base)?.int(at)? as u32),
                None => None,
            },
            count: 0,
            body,
        }))
    }

    fn repeat_stmt(
        &mut self,
        st: &'a Stmt,
        count: &'a Expr,
        body: Stmts<'a>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        Ok(Flow::Push(Frame::Repeat {
            left: self.value(count, env, base)?.int(at)?,
            body,
        }))
    }

    fn return_stmt(&mut self, e: Option<&'a Expr>, env: &mut Env, base: usize) -> R<Flow<'a>> {
        Ok(match e {
            Some(e) => Flow::Return(self.value(e, env, base)?),
            None => Flow::Return(Val::Unit),
        })
    }
}
