//! The expression forms `eval` forwards to, each in its own frame so that
//! `eval`'s stays small: a nesting the checker accepts stacks `eval` once
//! per level (tests/it/rv22/limits.rs; ldh-check's gotchas on `call`).

use ldh_check::ty::Ty;
use ldh_syntax::ast::{
    CastExpr, Expr, IfExpr, IndexExpr, LitKind, NameRef, ParenExpr, TupleExpr, UnOp, UnaryExpr,
};
use ldh_tables::{Scalar, Value, bit_not, one_type};

use crate::arith::int_literal;
use crate::depth::FORM_WEIGHT;
use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::{Val, to_scalar};

impl<'a> Exec<'_, 'a> {
    pub(crate) fn name_expr(
        &mut self,
        n: NameRef<'a>,
        e: Expr<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        self.name(n.name().map(|n| n.text).unwrap_or(""), e, env, base)
    }

    pub(crate) fn paren(&mut self, p: ParenExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let inner = self.need(p.inner(), p.0.text())?;
        self.eval(inner, env, base)
    }

    pub(crate) fn unary(&mut self, u: UnaryExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let operand = self.need(u.operand(), u.0.text())?;
        let v = self.eval(operand, env, base)?;
        unary_apply(u, v)
    }
}

/// `-n`: an integer whose negation its type does not hold (a signed
/// minimum) is the overflow debug check (question 400, provisional).
fn negate(n: Value, at: &str) -> R<Value> {
    one_type::neg(n)
        .map_err(|e| crate::arith::overflow_fault(crate::error::OverflowOp::Neg, n, 0, e, at))
}

/// `op v` once `v` is known, out of `unary`'s frame.
fn unary_apply<'a>(u: UnaryExpr<'a>, v: Val<'a>) -> R<Val<'a>> {
    let at = u.0.text();
    {
        match (u.op(), v) {
            (Some(UnOp::Not), v) => Ok(Val::Num(Value::bool(!v.truth(at)?))),
            (Some(UnOp::Neg), Val::IntLit(n)) => n
                .checked_neg()
                .map(Val::IntLit)
                .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at)),
            (Some(UnOp::Neg), Val::Num(n)) => negate(n, at).map(Val::Num),
            (Some(UnOp::Neg), v @ Val::FixedLit(_)) => {
                negate(to_scalar(&v, Scalar::Fx, at)?, at).map(Val::Num)
            }
            (Some(UnOp::Neg), Val::Vec2(x, y)) => Ok(Val::Vec2(negate(x, at)?, negate(y, at)?)),
            (Some(UnOp::BitNot), Val::Num(n)) => bit_not(n)
                .map(Val::Num)
                .map_err(|err| Fault::arith(err, at)),
            (Some(UnOp::BitNot), Val::IntLit(n)) => Ok(Val::IntLit(!n)),
            _ => Err(Unsupported::new("a unary operand", at).into()),
        }
    }
}

impl<'a> Exec<'_, 'a> {
    /// Every other form, each forwarded again, since casts, indexing, `if`
    /// and tuples nest too.
    pub(crate) fn eval_form(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        if let Expr::Cast(_) | Expr::Index(_) | Expr::If(_) | Expr::Tuple(_) = e {
            self.deeper(FORM_WEIGHT, e.syntax().text())?;
            let out = self.nesting_form(e, env, base);
            self.shallower(FORM_WEIGHT);
            return out;
        }
        self.leaf_form(e, env, base)
    }

    fn nesting_form(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        match e {
            Expr::Cast(c) => self.cast_expr(c, e, env, base),
            Expr::Index(ix) => self.index_expr(ix, env, base),
            Expr::If(i) => self.if_expr(i, env, base),
            Expr::Tuple(t) => self.tuple_expr(t, e, env, base),
            _ => unreachable!("eval_form sends only nesting forms"),
        }
    }

    fn cast_expr(
        &mut self,
        c: CastExpr<'a>,
        e: Expr<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        let at = c.0.text();
        let o = self.need(c.operand(), at)?;
        let v = self.eval(o, env, base)?;
        let v = self.flipped_operand(o, v);
        self.cast(v, self.ty(e.syntax()), c.kind(), at)
    }

    /// Cast or operator operand `o`, of value `v`, as the checker typed it:
    /// `~0 as u8` is 255, `~` on a literal flipping within the cast's type
    /// (rulings ▸ Fifty-second round 8; ldh-check's complement.rs), where
    /// `~0` evaluates to -1, and `y & ~1` with `y: u8` is 254, within the
    /// partner's (04 §6, Revision 84). Any other value is `v`.
    #[inline(never)]
    pub(crate) fn flipped_operand(&self, o: Expr<'a>, v: Val<'a>) -> Val<'a> {
        match (&v, self.ty(o.syntax())) {
            (Val::IntLit(_), Some(Ty::IntLit(c))) => Val::IntLit(*c),
            _ => v,
        }
    }

    fn index_expr(&mut self, ix: IndexExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let v = self.eval(self.need(ix.base(), ix.0.text())?, env, base)?;
        self.index_rest(ix, v, env, base)
    }

    fn index_rest(
        &mut self,
        ix: IndexExpr<'a>,
        v: Val<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        let at = ix.0.text();
        let i = self.eval(self.need(ix.index(), at)?, env, base)?.int(at)?;
        match v {
            Val::Array(items) => {
                let len = items.len();
                usize::try_from(i)
                    .ok()
                    .and_then(|i| items.into_iter().nth(i))
                    .ok_or_else(|| DebugCheck::Bounds { index: i, len }.into())
            }
            _ => Err(Unsupported::new("an index into a value that is not an array", at).into()),
        }
    }

    fn if_expr(&mut self, i: IfExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = i.0.text();
        let c = self.eval(self.need(i.cond(), at)?, env, base)?;
        let branch = if c.truth(at)? {
            i.then_value()
        } else {
            i.else_value()
        };
        self.eval(self.need(branch, at)?, env, base)
    }

    fn tuple_expr(
        &mut self,
        t: TupleExpr<'a>,
        e: Expr<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        let at = t.0.text();
        let items: Vec<Expr<'a>> = t.items().collect();
        let comp = match self.ty(e.syntax()) {
            Some(Ty::V2) => Scalar::Px,
            Some(Ty::Vel2) => Scalar::Fx,
            _ => {
                return Err(
                    Unsupported::new("a tuple the checker did not type as v2 or vel2", at).into(),
                );
            }
        };
        let [x, y] = items.as_slice() else {
            return Err(Unsupported::new("a tuple of other than two", at).into());
        };
        let x = self.eval(*x, env, base)?;
        let y = self.eval(*y, env, base)?;
        Ok(Val::Vec2(
            to_scalar(&x, comp, at)?,
            to_scalar(&y, comp, at)?,
        ))
    }

    /// The forms that do not nest an expression: literals, implicit members
    /// and `spawn` (whose arguments are evaluated after the slot is taken).
    fn leaf_form(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = e.syntax().text();
        match e {
            Expr::Literal(l) => match l.kind() {
                LitKind::Int => int_literal(l.text())
                    .map(Val::IntLit)
                    .ok_or_else(|| Unsupported::new("an integer literal", at).into()),
                LitKind::Fixed => Ok(Val::FixedLit(l.text())),
                LitKind::True => Ok(Val::Num(Value::bool(true))),
                LitKind::False => Ok(Val::Num(Value::bool(false))),
                LitKind::None => Ok(Val::Actor(None)),
                _ => Err(Unsupported::new("a text or character value", at).into()),
            },
            Expr::Member(m) => match self.ty(e.syntax()) {
                Some(Ty::Enum(name)) => {
                    let member = m.name().map(|n| n.text).unwrap_or("");
                    self.enum_member(&name.clone(), member, at)
                }
                _ => Err(
                    Unsupported::new("an implicit member of a type other than an enum", at).into(),
                ),
            },
            Expr::Spawn(s) => {
                let kind = s.kind_name().map(|n| n.text).unwrap_or("");
                let pool = s.pool().map(|n| n.text);
                let r = self.spawn(kind, pool, s.args().collect(), env, base, at)?;
                Ok(Val::Actor(r))
            }
            Expr::OptField(_) | Expr::Coalesce(_) => {
                Err(Unsupported::new(crate::error::OPTIONAL_CHAIN, at).into())
            }
            _ => Err(Unsupported::new("an expression the interpreter does not run yet", at).into()),
        }
    }
}
