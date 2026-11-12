//! Statements: what each one does when its trail reaches it (04 ▸ 3, 04 ▸
//! 4, 04 ▸ 6 for compound assignment). The statements that wait or move
//! control between trails are in control.rs.

use ldh_syntax::ast::{
    self, AssignStmt, CallStmt, Expr, IfStmt, LetStmt, Node, SpawnStmt, Stmt, StmtKind, VarStmt,
};
use ldh_tables::{BinOp, SatOp};

use crate::arith::shift;
use crate::error::{Fault, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::{Env, Frame};
use crate::value::{Val, scalar_of, store_like};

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
                self.compound(a, op, &cur, v, at)?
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
        env.push(name, self.local_value(v, l.ty(), at)?);
        Ok(Flow::Next)
    }

    fn var_stmt(&mut self, v: VarStmt<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = v.0.text();
        let name = self.need(v.name(), at)?.text;
        let value = match v.value() {
            Some(e) => self.eval(e, env, base)?,
            None => return Err(Unsupported::new("a `var` without a value", at).into()),
        };
        env.push(name, self.local_value(value, v.ty(), at)?);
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
        let name = callee.base().map(|n| n.text).unwrap_or("");
        let args: Vec<_> = c.args().collect();
        self.deeper(crate::depth::CALL_WEIGHT, at)?;
        let out = self.user_call(name, &args, env, base, at);
        self.shallower(crate::depth::CALL_WEIGHT);
        Ok(match out? {
            crate::call::Called::Value(_) => Flow::Next,
            crate::call::Called::Stopped => Flow::Stop,
        })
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

    /// A local's value: a written scalar type converts it; otherwise it
    /// keeps the value's own type (a literal stays a literal: the checker
    /// does not record a literal-only local's type at its declaration).
    fn local_value(&self, v: Val<'a>, ty: Option<ast::TypeRef<'a>>, at: &str) -> R<Val<'a>> {
        let Some(t) = ty else { return Ok(v) };
        match self.ty(t.0).cloned() {
            Some(ty) => crate::value::store_as(v, &crate::value::Storage::of(&ty, at)?, at),
            None => match t.0.text().parse::<ldh_tables::Scalar>() {
                Ok(s) => crate::value::store_as(v, &crate::value::Storage::Scalar(s), at),
                Err(_) => Ok(v),
            },
        }
    }

    fn compound(
        &self,
        a: AssignStmt<'a>,
        op: ast::BinOp,
        cur: &Val<'a>,
        v: Val<'a>,
        at: &str,
    ) -> R<Val<'a>> {
        use ast::BinOp as S;
        let Val::Num(x) = cur else {
            return self.untyped_compound(a, op, cur, v, at);
        };
        // A shift's count is any unsigned integer, never converted to the
        // target's type (04 ▸ 6, shifts).
        if let S::Shl | S::Shr = op {
            let shifted = shift(op == S::Shl, cur, &v, at)?;
            return store_like(shifted, cur, at);
        }
        let e = match &v {
            Val::Num(e) => *e,
            lit => crate::value::to_scalar(lit, x.ty(), at)?,
        };
        let r = match op {
            S::SatAdd => ldh_tables::compound_saturating(SatOp::Add, *x, e),
            S::SatSub => ldh_tables::compound_saturating(SatOp::Sub, *x, e),
            _ => ldh_tables::compound(table(op, at)?, *x, e),
        };
        r.map(Val::Num).map_err(|err| Fault::arith(err, at))
    }
}

impl<'a> Exec<'_, 'a> {
    /// Compound assignment `a` to an untyped local, a literal-only `var`
    /// this interpreter keeps as its literal (leaf r1IqLV): the operation as
    /// written, except where it needs a type, a saturating one, a shift by
    /// a typed count or a fixed-point local's shift, which is done in the
    /// local's type as the checker typed it (03 ▸ Inference; 04 ▸ 6: `x op=
    /// e` computes in `x`'s type).
    #[inline(never)]
    fn untyped_compound(
        &self,
        a: AssignStmt<'a>,
        op: ast::BinOp,
        cur: &Val<'a>,
        v: Val<'a>,
        at: &str,
    ) -> R<Val<'a>> {
        use ast::BinOp as S;
        // A fixed-point local's shift has no literal semantics at all (its
        // raw bits are its type's), whatever the count (review rv30 F3).
        let needs_type = match op {
            S::SatAdd | S::SatSub => true,
            S::Shl | S::Shr => !matches!(v, Val::IntLit(_)) || matches!(cur, Val::FixedLit(_)),
            _ => false,
        };
        let ty = a.place().and_then(|p| self.ty(p.0)).and_then(scalar_of);
        match (cur, ty) {
            (Val::IntLit(_) | Val::FixedLit(_), Some(s))
                if needs_type && (s.integer() || s.frac() > 0) =>
            {
                let typed = Val::Num(crate::value::to_scalar(cur, s, at)?);
                self.compound(a, op, &typed, v, at)
            }
            _ => crate::arith::operate(op, cur, &v, at),
        }
    }
}

/// The pool of `spawn K(…) in pool`.
fn spawn_pool<'a>(n: Node<'a>) -> Option<&'a str> {
    let mut words = n.words().skip(2);
    words.next().filter(|w| w.text == "in")?;
    words.next().map(|w| w.text)
}

/// A compound operator's ldh-tables operator; a wrap's is its plain one,
/// since `compound` converts the result back to the place's type, wrapping
/// (arith.rs ▸ table_op).
fn table(op: ast::BinOp, at: &str) -> R<BinOp> {
    use ast::BinOp as S;
    Ok(match op {
        S::Add | S::WrapAdd => BinOp::Add,
        S::Sub | S::WrapSub => BinOp::Sub,
        S::Mul | S::WrapMul => BinOp::Mul,
        S::Div => BinOp::Div,
        S::Rem => BinOp::Rem,
        S::BitAnd => BinOp::BitAnd,
        S::BitOr => BinOp::BitOr,
        S::BitXor => BinOp::BitXor,
        _ => return Err(Unsupported::new("a compound operator", at).into()),
    })
}
