//! Statements: what each one does when its trail reaches it (04 ▸ 3, 04 ▸
//! 4, 04 ▸ 6 for compound assignment). The statements that wait or move
//! control between trails are in control.rs.

use ldh_syntax::ast::{
    self, AssignStmt, CallStmt, Expr, IfStmt, LetStmt, Node, SpawnStmt, Stmt, StmtKind, VarStmt,
};
use ldh_tables::Value;

use crate::arith::{compound_scalar, shift};
use crate::error::{Fault, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::{Env, Frame};
use crate::value::Val;

/// The statement tag the trace's `at` names a resume point by: the S2
/// prototype's statement kinds (`spikes/s2/interp.py` ▸ `stmt`), which the
/// frozen traces hold.
pub fn stmt_label(s: &Stmt<'_>) -> &'static str {
    match s.kind() {
        StmtKind::Let | StmtKind::Var => "let",
        StmtKind::Assign => "set",
        StmtKind::Call => "pcall",
        StmtKind::If | StmtKind::IfLet => "if",
        StmtKind::Guard => "guard",
        StmtKind::Match => "match",
        StmtKind::While => "while",
        StmtKind::Loop => "loop",
        StmtKind::Repeat => "repeat",
        StmtKind::For => "for",
        StmtKind::Break => "break",
        StmtKind::Continue => "continue",
        StmtKind::Return => "return",
        StmtKind::Spawn => "spawn",
        StmtKind::Kill => "kill",
        StmtKind::Goto => "goto",
        StmtKind::Emit => "emit",
        StmtKind::Wait => {
            let n = s.syntax();
            if n.has_word("until") {
                "until"
            } else if n.has_word("press") {
                "press"
            } else if n.has_word("release") {
                "release"
            } else {
                "wait"
            }
        }
        StmtKind::Yield => "yield",
        StmtKind::Race => "race",
        StmtKind::Par => "par",
        StmtKind::Suspend => "suspend",
        StmtKind::Cut => "cut",
        StmtKind::Play => "play",
        StmtKind::Music => "music",
        StmtKind::Anim => "anim",
        StmtKind::Text => "text",
        StmtKind::Await => "await",
        StmtKind::Allow => "allow",
        StmtKind::Test => "test",
    }
}

/// The error for a statement the interpreter does not run yet.
pub(crate) fn not_yet(n: Node<'_>) -> Fault {
    Unsupported::new("a statement the interpreter does not run yet", n.text()).into()
}

impl<'a> Exec<'_, 'a> {
    /// Runs one statement. Every arm only forwards to a helper: `stmt` is
    /// on every recursion through statements (a call's body, an `emit`'s
    /// handler), so its own frame is part of each level's cost (depth.rs).
    pub(crate) fn stmt(&mut self, st: Stmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        match st {
            Stmt::Assign(a) => self.assign(a, env, base),
            Stmt::Let(l) => self.let_stmt(l, env, base),
            Stmt::Var(v) => self.var_stmt(v, env, base),
            Stmt::Call(c) => self.call_stmt(c, env, base),
            Stmt::If(i) => self.if_stmt(i, env, base),
            Stmt::For(f) => self.for_loop(f, env, base),
            Stmt::Spawn(s) => self.spawn_stmt(s, env, base),
            Stmt::Other(kind, n) => self.other_stmt(kind, st, n, env, base),
            _ => Err(not_yet(st.syntax())),
        }
    }

    fn assign(&mut self, a: AssignStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = a.0.text();
        let place = self.place(self.need(a.place(), at)?, env, base)?;
        let v = self.eval(self.need(a.value(), at)?, env, base)?;
        let v = match a.op() {
            None => v,
            // Compound: in the target's type, its right operand checked
            // like `as` (04 ▸ 6).
            Some(op) => {
                let cur = self.read(&place, env, at)?;
                self.compound(op, &cur, v, at)?
            }
        };
        self.write(&place, v, env, at)?;
        Ok(Flow::Next)
    }

    fn let_stmt(&mut self, l: LetStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = l.0.text();
        let v = self.eval(self.need(l.value(), at)?, env, base)?;
        if let (Val::Actor(r), Some(b)) = (&v, l.else_block())
            && self.world.present(*r)?.is_none()
        {
            return Ok(Flow::Push(Frame::block(b, env.slots.len())));
        }
        let name = l
            .pattern()
            .and_then(|p| crate::arith::binder(&p))
            .ok_or_else(|| Unsupported::new("a `let` pattern other than a name", at))?;
        // Already of the local's type: the typed AST fitted it there.
        env.push(name, v);
        Ok(Flow::Next)
    }

    fn var_stmt(&mut self, v: VarStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = v.0.text();
        let name = self.need(v.name(), at)?.text;
        let value = match v.value() {
            Some(e) => self.eval(e, env, base)?,
            None => return Err(Unsupported::new("a `var` without a value", at).into()),
        };
        env.push(name, value);
        Ok(Flow::Next)
    }

    /// A `fn` or `proc` called as a statement, weighed as a call in an
    /// expression is (depth.rs).
    fn call_stmt(&mut self, c: CallStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = c.0.text();
        let callee = self.need(c.callee(), at)?;
        if callee.is_chained() {
            return Err(Unsupported::new(crate::error::OPTIONAL_CHAIN, at).into());
        }
        let (call, id) = self.typed_call_stmt(c)?;
        self.deeper(crate::depth::CALL_WEIGHT, at)?;
        let out = self.typed_call(call, id, env, base, at);
        self.shallower(crate::depth::CALL_WEIGHT);
        Ok(match out? {
            crate::call::Called::Value(_) => Flow::Next,
            crate::call::Called::Stopped => Flow::Stop,
        })
    }

    /// The typed call of call statement `c` and its callee, its scope set;
    /// out of line, off the statement chain's frames (depth.rs).
    #[inline(never)]
    fn typed_call_stmt(
        &mut self,
        c: CallStmt<'a>,
    ) -> R<(&'a ldh_ir::ast::Call, ldh_ir::ast::CallableId)> {
        let at = c.0.text();
        let key = crate::bridge::cst_key(self.key(c.0));
        let (call, scope) = self
            .model
            .index
            .call(&key)
            .ok_or_else(|| Unsupported::new(crate::eval::NOT_TYPED, at))?;
        self.scope = scope;
        match call.callee {
            ldh_ir::ast::Callee::Fn(id) | ldh_ir::ast::Callee::Proc(id) => Ok((call, id)),
            _ => Err(Unsupported::new(
                "a call statement of a built-in or a ring (not run yet)",
                at,
            )
            .into()),
        }
    }

    fn if_stmt(&mut self, i: IfStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = i.0.text();
        // Conditions as clauses (rulings ▸ Forty-seventh round 8, 9 and
        // 13) are leaf VFAGKn's interpreter half.
        if !i.is_plain() {
            return Err(Unsupported::new("a chained condition or a `let` clause", at).into());
        }
        for b in i.if_branches() {
            let taken = match b.clauses.first() {
                Some(ast::Clause::Test(c)) => self.eval(*c, env, base)?.truth(at)?,
                _ => true,
            };
            if taken {
                return Ok(Flow::Push(Frame::block(b.block, env.slots.len())));
            }
        }
        Ok(Flow::Next)
    }

    fn spawn_stmt(&mut self, s: SpawnStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = s.0.text();
        let kind = s.kind_name().map(|n| n.text).unwrap_or("");
        let pool = spawn_pool(s.0);
        let r = self.spawn(kind, pool, s.args().collect(), env, base, at)?;
        Ok(match (r, s.else_block()) {
            (None, Some(b)) => Flow::Push(Frame::block(b, env.slots.len())),
            _ => Flow::Next,
        })
    }

    /// `loop`, `while`, `repeat`, `break`, `continue`, `return`, and the
    /// statements in control.rs.
    fn other_stmt(
        &mut self,
        kind: StmtKind,
        st: Stmt<'a>,
        n: Node<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        match kind {
            StmtKind::Loop => self.loop_stmt(st),
            StmtKind::While => self.while_stmt(st, env, base),
            StmtKind::Repeat => self.repeat_stmt(st, env, base),
            StmtKind::Break => Ok(Flow::Break),
            StmtKind::Continue => Ok(Flow::Continue),
            StmtKind::Return => self.return_stmt(st, env, base),
            _ => self.control_stmt(kind, st, n, env, base),
        }
    }

    fn loop_stmt(&mut self, st: Stmt<'a>) -> R<Flow<'a>> {
        let body = self.need(st.blocks().next(), st.syntax().text())?;
        Ok(Flow::Push(Frame::Loop { body }))
    }

    fn while_stmt(&mut self, st: Stmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = st.syntax().text();
        let exprs: Vec<Expr<'a>> = st.exprs().collect();
        Ok(Flow::Push(Frame::While {
            cond: self.need(exprs.first().copied(), at)?,
            max: match exprs.get(1) {
                Some(e) => Some(self.eval(*e, env, base)?.int(at)? as u32),
                None => None,
            },
            count: 0,
            body: self.need(st.blocks().next(), at)?,
        }))
    }

    fn repeat_stmt(&mut self, st: Stmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = st.syntax().text();
        let count = self.need(st.exprs().next(), at)?;
        Ok(Flow::Push(Frame::Repeat {
            left: self.eval(count, env, base)?.int(at)?,
            body: self.need(st.blocks().next(), at)?,
        }))
    }

    fn return_stmt(&mut self, st: Stmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        Ok(match st.exprs().next() {
            Some(e) => Flow::Return(self.eval(e, env, base)?),
            None => Flow::Return(Val::Unit),
        })
    }

    /// `x op= e` once `x`'s value `cur` and `e`'s value `v` are known: `v`
    /// arrives from the typed AST in the type its rewrite `x = x op e`
    /// gives the operator (part 12 ▸ The sugar table), a `Dir` already its
    /// unit `v2`, so nothing here converts.
    fn compound(&self, op: ast::BinOp, cur: &Val, v: Val, at: &str) -> R<Val> {
        use ast::BinOp as S;
        let c = |x: Value, e: Value| compound_scalar(op, x, e, at);
        Ok(match (cur, v) {
            (Val::Num(x), v) if matches!(op, S::Shl | S::Shr) => {
                Val::Num(shift(op == S::Shl, *x, v.int(at)?, at)?)
            }
            (Val::Num(x), Val::Num(e)) => Val::Num(c(*x, e)?),
            (Val::Vec2(x, y), Val::Vec2(a, b)) => Val::Vec2(c(*x, a)?, c(*y, b)?),
            (Val::Vec2(x, y), Val::Num(k)) => Val::Vec2(c(*x, k)?, c(*y, k)?),
            _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
        })
    }
}

/// The pool of `spawn K(…) in pool`.
fn spawn_pool<'a>(n: Node<'a>) -> Option<&'a str> {
    let mut words = n.words().skip(2);
    words.next().filter(|w| w.text == "in")?;
    words.next().map(|w| w.text)
}
