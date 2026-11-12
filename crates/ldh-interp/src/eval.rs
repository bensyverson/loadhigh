//! Expression evaluation over ldh-tables' primitives (04 ▸ 6), names read
//! through the checker's resolutions and types.

use ldh_check::ty::Ty;
use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{self, BinExpr, Expr};
use ldh_tables::{Scalar, Value, checked_as, convert};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::model::button;
use crate::trail::Env;
use crate::value::{Val, scalar_of, to_scalar};

use crate::depth::{EVAL_WEIGHT, MAX_DEPTH};

/// The limit `eval` stops with past `MAX_DEPTH`; out of line, off `eval`'s
/// frame.
fn too_deep(e: Expr<'_>) -> Fault {
    Fault::limit(Limit::Depth, e.syntax().text())
}

impl<'a> Exec<'_, 'a> {
    /// The value of `e`, with `env` the trail's locals above `base`.
    ///
    /// Every arm only forwards to a helper: `eval` is on every recursion
    /// through an expression, so its own frame is the budget for the
    /// checker's deepest programs (forms.rs; tests/it/rv22/limits.rs).
    pub fn eval(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        if self.world.depth + EVAL_WEIGHT > MAX_DEPTH {
            return Err(too_deep(e));
        }
        self.world.depth += EVAL_WEIGHT;
        let out = match e {
            Expr::Name(n) => self.name_expr(n, e, env, base),
            Expr::Paren(p) => self.paren(p, env, base),
            Expr::Binary(b) => self.binary(b, env, base),
            Expr::Unary(u) => self.unary(u, env, base),
            Expr::Call(c) => self.call(c, env, base),
            Expr::Field(f) => self.field(f, env, base),
            _ => self.eval_form(e, env, base),
        };
        self.world.depth -= EVAL_WEIGHT;
        out
    }

    pub fn need<T>(&self, x: Option<T>, at: &str) -> R<T> {
        x.ok_or_else(|| Unsupported::new("a malformed expression", at).into())
    }

    /// The checker's type of `n`.
    pub fn ty(&self, n: ast::Node<'a>) -> Option<&'a Ty> {
        self.model.program.expr_types.get(&self.key(n))
    }

    pub fn enum_member(&self, name: &str, member: &str, at: &str) -> R<Val<'a>> {
        let members = self.model.program.symbols.enums.get(name);
        members
            .and_then(|m| m.iter().position(|x| *x == member))
            .map(|i| Val::Num(Value::new(i as i64, Scalar::U8)))
            .ok_or_else(|| Unsupported::new("an enum member", at).into())
    }

    pub(crate) fn name(
        &mut self,
        name: &'a str,
        e: Expr<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        let at = e.syntax().text();
        let res = self.res(e.syntax()).cloned();
        if let Some(p) = self.name_root(name, res.as_ref(), env, base)? {
            return self.read(&p, env, at);
        }
        match (res, name) {
            (Some(Resolution::Item(Def::Const)), _) => self.constant(name, at),
            (Some(Resolution::Builtin), "ticks") => Ok(Val::Num(Value::new(
                i64::from(self.world.ticks),
                Scalar::U32,
            ))),
            (Some(Resolution::Builtin), "self") => match self.owner {
                crate::memory::OwnerId::Actor { group, slot } => {
                    Ok(Val::Actor(Some(self.world.reference(group, slot))))
                }
                crate::memory::OwnerId::Scene => {
                    Err(Unsupported::new("`self` in a scene", at).into())
                }
            },
            _ => Err(Unsupported::new("a name the interpreter cannot read yet", at).into()),
        }
    }

    /// `a op b`. Only the left operand is evaluated here, since a
    /// right-nested chain stacks this frame once per level (`binary_rest`).
    fn binary(&mut self, b: BinExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let lhs = self.need(b.lhs(), b.0.text())?;
        if let Expr::Binary(_) = lhs {
            return self.left_chain(b, env, base);
        }
        let l = self.eval(lhs, env, base)?;
        self.binary_rest(b, l, env, base)
    }

    /// A left-nested chain (`a + b - c`, any operators), folded in a loop,
    /// leftmost operand first, so that the checker's longest sum stacks one
    /// level rather than one per term (review rv25 F1: its depth left
    /// nothing for the `emit`s around it).
    fn left_chain(&mut self, b: BinExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let mut spine = vec![b];
        let mut lhs = self.need(b.lhs(), b.0.text())?;
        while let Expr::Binary(inner) = lhs {
            spine.push(inner);
            lhs = self.need(inner.lhs(), inner.0.text())?;
        }
        let mut l = self.eval(lhs, env, base)?;
        while let Some(b) = spine.pop() {
            l = self.binary_rest(b, l, env, base)?;
        }
        Ok(l)
    }

    fn binary_rest(
        &mut self,
        b: BinExpr<'a>,
        l: Val<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Val<'a>> {
        use ast::BinOp as S;
        let at = b.0.text();
        let op = self.need(b.op(), at)?;
        let rhs = self.need(b.rhs(), at)?;
        // `&&` and `||` short-circuit, left to right (04 ▸ 6).
        if let S::And | S::Or = op {
            let lt = l.truth(at)?;
            if lt == (op == S::Or) {
                return Ok(Val::Num(Value::bool(lt)));
            }
            let r = self.rhs(rhs, env, base, at)?.truth(at)?;
            return Ok(Val::Num(Value::bool(r)));
        }
        let r = self.rhs(rhs, env, base, at)?;
        self.operate(b, op, l, r)
    }

    /// A binary operator's right operand, weighed for the frames a
    /// right-nested chain stacks (depth.rs).
    fn rhs(&mut self, rhs: Expr<'a>, env: &mut Env<'a>, base: usize, at: &str) -> R<Val<'a>> {
        self.deeper(crate::depth::RHS_WEIGHT, at)?;
        let out = self.eval(rhs, env, base);
        self.shallower(crate::depth::RHS_WEIGHT);
        out
    }

    /// `l op r`, the operands of `b`, once both are evaluated: a
    /// reference compares as it reads now, so one to a freed or reused slot
    /// equals `none`. Out of `binary`'s frame, which a left-nested sum
    /// stacks once per term.
    fn operate(&self, b: BinExpr<'a>, op: ast::BinOp, l: Val<'a>, r: Val<'a>) -> R<Val<'a>> {
        use ast::BinOp as S;
        let at = b.0.text();
        let (l, r) = self.flipped_operands(b, l, r);
        let (l, r) = self.dir_operands(b, op, l, r);
        match (op, &l, &r) {
            (S::Shl | S::Shr, Val::IntLit(_), Val::Num(_))
            | (S::Shl | S::Shr, Val::FixedLit(_), _) => {
                return self.literal_shift(b, op == S::Shl, &l, &r);
            }
            (S::SatAdd | S::SatSub, Val::IntLit(_), Val::IntLit(_)) => {
                return self.literal_saturate(b, op, &l, &r);
            }
            (_, Val::IntLit(_) | Val::FixedLit(_), Val::IntLit(_) | Val::FixedLit(_))
                if !matches!(op, S::Shl | S::Shr) =>
            {
                return self.literal_arith(b, op, &l, &r);
            }
            _ => {}
        }
        let now = |v: Val<'a>| -> R<Val<'a>> {
            match v {
                Val::Actor(x) => Ok(Val::Actor(self.world.present(x)?)),
                v => Ok(v),
            }
        };
        crate::arith::operate(op, &now(l)?, &now(r)?, at)
    }

    /// The operands of `b`, `l` and `r`, each a literal `~` flipped where
    /// the checker flipped it beside a typed partner ([`Self::flipped_operand`]).
    #[inline(never)]
    fn flipped_operands(&self, b: BinExpr<'a>, l: Val<'a>, r: Val<'a>) -> (Val<'a>, Val<'a>) {
        let l = match b.lhs() {
            Some(o) => self.flipped_operand(o, l),
            None => l,
        };
        let r = match b.rhs() {
            Some(o) => self.flipped_operand(o, r),
            None => r,
        };
        (l, r)
    }

    /// A literal shifted by a typed count `r`, or a fixed-point literal by
    /// any count, in the type the checker gave shift `b`: a literal again
    /// where the count is a constant it folds (`1 << SH`, exact), the
    /// local's type where the literal is a literal-only local, which this
    /// interpreter keeps as its literal (`k << c`, `k` a `u8` or an `fx` by
    /// 03 ▸ Inference; leaf r1IqLV, review rv30 F3). Anything else the
    /// checker refuses (rulings ▸ Fifty-first round 7 and 10), and it stops
    /// (arith.rs ▸ shift).
    #[inline(never)]
    fn literal_shift(&self, b: BinExpr<'a>, left: bool, l: &Val<'a>, r: &Val<'a>) -> R<Val<'a>> {
        let at = b.0.text();
        match self.ty(b.0) {
            Some(Ty::IntLit(_)) => match l {
                Val::IntLit(x) => {
                    let n = u32::try_from(r.int(at)?)
                        .map_err(|_| Unsupported::new("a negative shift count", at))?;
                    crate::arith::exact_shift(left, *x, n, at)
                }
                _ => crate::arith::shift(left, l, r, at),
            },
            Some(t) => match scalar_of(t).filter(|s| s.integer() || s.frac() > 0) {
                Some(s) => crate::arith::shift(left, &Val::Num(to_scalar(l, s, at)?), r, at),
                None => crate::arith::shift(left, l, r, at),
            },
            None => crate::arith::shift(left, l, r, at),
        }
    }

    /// `l +| r` or `l -| r` on two literals, in the integer type the
    /// checker gave `b`: the smallest type both literals fit (rulings ▸
    /// Fifty-first round 9), or a literal-only local's type, which this
    /// interpreter keeps as its literal. Untyped, the literals' own type.
    #[inline(never)]
    fn literal_saturate(
        &self,
        b: BinExpr<'a>,
        op: ast::BinOp,
        l: &Val<'a>,
        r: &Val<'a>,
    ) -> R<Val<'a>> {
        let at = b.0.text();
        let sat = if op == ast::BinOp::SatAdd {
            ldh_tables::SatOp::Add
        } else {
            ldh_tables::SatOp::Sub
        };
        match self.ty(b.0).and_then(scalar_of).filter(|s| s.integer()) {
            Some(s) => crate::arith::saturate(
                sat,
                &Val::Num(to_scalar(l, s, at)?),
                &Val::Num(to_scalar(r, s, at)?),
                at,
            ),
            None => crate::arith::saturate(sat, l, r, at),
        }
    }

    /// `l op r` on two literals, in the number type the checker gave `b`
    /// when it gave one: a literal-only local is its literals' type (03 ▸
    /// Inference), which this interpreter keeps as its literal, so `k - 1`
    /// with `k` a `u8` 0 overflows (rulings ▸ Fifty-second round 1). Where
    /// the checker types `b` a literal, it is exact (04 ▸ 6). A comparison
    /// is exact either way.
    #[inline(never)]
    fn literal_arith(
        &self,
        b: BinExpr<'a>,
        op: ast::BinOp,
        l: &Val<'a>,
        r: &Val<'a>,
    ) -> R<Val<'a>> {
        let at = b.0.text();
        let typed = match self.ty(b.0) {
            Some(Ty::IntLit(_)) | None => None,
            Some(t) => scalar_of(t).filter(|s| s.integer() || s.frac() > 0),
        };
        match typed {
            Some(s) => crate::arith::operate(
                op,
                &Val::Num(to_scalar(l, s, at)?),
                &Val::Num(to_scalar(r, s, at)?),
                at,
            ),
            None => crate::arith::operate(op, l, r, at),
        }
    }

    /// `v as T` or `v as! T`, T the checker's type of the cast (04 ▸ 6).
    pub(crate) fn cast(
        &self,
        v: Val<'a>,
        ty: Option<&Ty>,
        kind: ast::CastKind,
        at: &str,
    ) -> R<Val<'a>> {
        let ty = ty.ok_or_else(|| Unsupported::new("a cast the checker did not type", at))?;
        let target = scalar_of(ty)
            .ok_or_else(|| Unsupported::new("a cast to a type that is not a number", at))?;
        // `as` is the checked cast and `as!` the wrapping one (04 ▸ 6).
        let checked = kind == ast::CastKind::Checked;
        let out = match v {
            // A literal's value is exact, so a checked `as` checks it.
            Val::IntLit(n) if checked => {
                let wide = [Scalar::I32, Scalar::U32]
                    .into_iter()
                    .find(|s| s.lo() <= n && n <= s.hi())
                    .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at))?;
                checked_as(Value::new(n, wide), target).map_err(DebugCheck::Narrowing)?
            }
            Val::IntLit(_) | Val::FixedLit(_) => to_scalar(&v, target, at)?,
            Val::Num(n) if checked => checked_as(n, target).map_err(DebugCheck::Narrowing)?,
            Val::Num(n) => convert(n, target),
            _ => return Err(Unsupported::new("a cast of a value that is not a number", at).into()),
        };
        if let (Ty::Enum(name), true) = (ty, checked) {
            let members = self
                .model
                .program
                .symbols
                .enums
                .get(name.as_str())
                .map_or(0, |m| m.len());
            if out.raw() < 0 || out.raw() as usize >= members {
                let value = match v {
                    Val::Num(n) => n.raw(),
                    _ => out.raw(),
                };
                return Err(DebugCheck::EnumRange { value, members }.into());
            }
        }
        Ok(Val::Num(out))
    }

    /// `r.alive` (question 280): true while `r`'s actor is live and not
    /// killed this tick, as `Kind.alive` reads; false for `none`, a killed
    /// actor and a freed or reused slot (review rv25 F11).
    fn alive(&self, r: Option<crate::value::ActorRef>) -> R<Val<'a>> {
        let alive = match r {
            Some(r) => self.world.resolve(r)?.is_some_and(|a| a.live && !a.killed),
            None => false,
        };
        Ok(Val::Num(Value::bool(alive)))
    }

    fn field(&mut self, f: ast::FieldExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = f.0.text();
        let base_expr = self.need(f.base(), at)?;
        let field = f.name().map(|n| n.text).unwrap_or("");
        if let Expr::Name(n) = base_expr {
            let name = n.name().map(|n| n.text).unwrap_or("");
            match (self.res(base_expr.syntax()), name) {
                (Some(Resolution::Builtin), "held" | "pressed" | "released") => {
                    let b = button(field).ok_or_else(|| Unsupported::new("a button", at))?;
                    let w = &self.world;
                    let v = match name {
                        "held" => w.held.has(b),
                        "pressed" => w.pressed(b),
                        _ => w.released(b),
                    };
                    return Ok(Val::Num(Value::bool(v)));
                }
                (Some(Resolution::Item(Def::Kind)), _) => {
                    if field == "alive" {
                        // False once killed this tick (04 ▸ 3).
                        return self.alive(self.single(name, at).ok());
                    }
                    let r = self.single(name, at)?;
                    let root = self.actor_field(r, field, at)?;
                    let p = crate::place::PlaceRef {
                        root,
                        path: Vec::new(),
                    };
                    return self.read(&p, env, at);
                }
                (Some(Resolution::Item(Def::Enum)), _) => return self.enum_member(name, field, at),
                _ => {}
            }
        }
        match self.eval(base_expr, env, base)? {
            Val::Actor(r) if field == "alive" => self.alive(r),
            Val::Actor(Some(r)) => {
                let root = self.actor_field(r, field, at)?;
                self.read(
                    &crate::place::PlaceRef {
                        root,
                        path: Vec::new(),
                    },
                    env,
                    at,
                )
            }
            Val::Actor(None) => Err(DebugCheck::DeadActor.into()),
            Val::Vec2(x, _) if field == "x" => Ok(Val::Num(x)),
            Val::Vec2(_, y) if field == "y" => Ok(Val::Num(y)),
            Val::Array(items) if field == "len" => Ok(Val::IntLit(items.len() as i64)),
            _ => Err(Unsupported::new("a field the interpreter cannot read yet", at).into()),
        }
    }
}
