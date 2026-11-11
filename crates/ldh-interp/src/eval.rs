//! Expression evaluation over ldh-tables' primitives (04 ▸ 6), names read
//! through the checker's resolutions and types.

use ldh_check::ty::Ty;
use ldh_check::{Def, Resolution};
use ldh_syntax::ast::{self, BinExpr, Expr, LitKind, UnOp};
use ldh_tables::{SatOp, Scalar, Value, bit_not, checked_as, convert, neg};

use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::Exec;
use crate::model::button;
use crate::trail::Env;
use crate::value::{Val, scalar_of, to_scalar};

use crate::arith::{arith, int_literal, saturate, shift, table_op};

impl<'a> Exec<'_, 'a> {
    /// The value of `e`, with `env` the trail's locals above `base`.
    pub fn eval(&mut self, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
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
            Expr::Name(n) => self.name(n.name().map(|n| n.text).unwrap_or(""), e, env, base),
            Expr::Paren(p) => self.eval(self.need(p.inner(), at)?, env, base),
            Expr::Binary(b) => self.binary(b, env, base),
            Expr::Unary(u) => {
                let v = self.eval(self.need(u.operand(), at)?, env, base)?;
                match (u.op(), v) {
                    (Some(UnOp::Not), v) => Ok(Val::Num(Value::bool(!v.truth(at)?))),
                    (Some(UnOp::Neg), Val::IntLit(n)) => Ok(Val::IntLit(-n)),
                    (Some(UnOp::Neg), Val::Num(n)) => Ok(Val::Num(neg(n))),
                    (Some(UnOp::Neg), v @ Val::FixedLit(_)) => {
                        Ok(Val::Num(neg(to_scalar(&v, Scalar::Fx, at)?)))
                    }
                    (Some(UnOp::Neg), Val::Vec2(x, y)) => Ok(Val::Vec2(neg(x), neg(y))),
                    (Some(UnOp::BitNot), Val::Num(n)) => bit_not(n)
                        .map(Val::Num)
                        .map_err(|err| Fault::arith(err, at)),
                    (Some(UnOp::BitNot), Val::IntLit(n)) => Ok(Val::IntLit(!n)),
                    _ => Err(Unsupported::new("a unary operand", at).into()),
                }
            }
            Expr::Cast(c) => {
                let v = self.eval(self.need(c.operand(), at)?, env, base)?;
                self.cast(v, self.ty(e.syntax()), c.kind(), at)
            }
            Expr::Field(f) => self.field(f, env, base),
            Expr::Index(ix) => {
                let v = self.eval(self.need(ix.base(), at)?, env, base)?;
                let i = self.eval(self.need(ix.index(), at)?, env, base)?.int(at)?;
                match v {
                    Val::Array(items) => {
                        let len = items.len();
                        usize::try_from(i)
                            .ok()
                            .and_then(|i| items.into_iter().nth(i))
                            .ok_or_else(|| DebugCheck::Bounds { index: i, len }.into())
                    }
                    _ => Err(
                        Unsupported::new("an index into a value that is not an array", at).into(),
                    ),
                }
            }
            Expr::Call(c) => self.call(c, env, base),
            Expr::If(i) => {
                let c = self.eval(self.need(i.cond(), at)?, env, base)?;
                let branch = if c.truth(at)? {
                    i.then_value()
                } else {
                    i.else_value()
                };
                self.eval(self.need(branch, at)?, env, base)
            }
            Expr::Tuple(t) => {
                let items: Vec<Expr<'a>> = t.items().collect();
                let comp = match self.ty(e.syntax()) {
                    Some(Ty::V2) => Scalar::Px,
                    Some(Ty::Vel2) => Scalar::Fx,
                    _ => {
                        return Err(Unsupported::new(
                            "a tuple the checker did not type as v2 or vel2",
                            at,
                        )
                        .into());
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
            _ => Err(Unsupported::new("an expression the interpreter does not run yet", at).into()),
        }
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

    fn name(&mut self, name: &str, e: Expr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        let at = e.syntax().text();
        let res = self.res(e.syntax()).cloned();
        if let Some(p) = self.name_root(name, res.as_ref(), env, base)? {
            return self.read(&p, env, at);
        }
        match (res, name) {
            (Some(Resolution::Item(Def::Const)), _) => {
                let (file, init) = self.model.consts[name];
                let saved = std::mem::replace(&mut self.file, file);
                let v = self.eval(init, &mut Env::default(), 0);
                self.file = saved;
                v
            }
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

    fn binary(&mut self, b: BinExpr<'a>, env: &mut Env<'a>, base: usize) -> R<Val<'a>> {
        use ast::BinOp as S;
        let at = b.0.text();
        let op = self.need(b.op(), at)?;
        let lhs = self.need(b.lhs(), at)?;
        let rhs = self.need(b.rhs(), at)?;
        let l = self.eval(lhs, env, base)?;
        // `&&` and `||` short-circuit, left to right (04 ▸ 6).
        if let S::And | S::Or = op {
            let lt = l.truth(at)?;
            if lt == (op == S::Or) {
                return Ok(Val::Num(Value::bool(lt)));
            }
            let r = self.eval(rhs, env, base)?.truth(at)?;
            return Ok(Val::Num(Value::bool(r)));
        }
        let r = self.eval(rhs, env, base)?;
        match op {
            S::Shl | S::Shr => shift(op == S::Shl, &l, r.int(at)?, at),
            S::SatAdd => saturate(SatOp::Add, &l, &r, at),
            S::SatSub => saturate(SatOp::Sub, &l, &r, at),
            _ => match table_op(op) {
                Some(t) => arith(t, &l, &r, at),
                None => Err(Unsupported::new("a range outside a `for`", at).into()),
            },
        }
    }

    /// `v as T` or `v as! T`, T the checker's type of the cast (04 ▸ 6).
    fn cast(&self, v: Val<'a>, ty: Option<&Ty>, kind: ast::CastKind, at: &str) -> R<Val<'a>> {
        let ty = ty.ok_or_else(|| Unsupported::new("a cast the checker did not type", at))?;
        let target = scalar_of(ty)
            .ok_or_else(|| Unsupported::new("a cast to a type that is not a number", at))?;
        let checked = kind == ast::CastKind::Checked;
        let out = match v {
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
                        let alive = match self.single(name, at) {
                            Ok(r) => self.world.resolve(r).is_some_and(|a| a.live && !a.killed),
                            Err(_) => false,
                        };
                        return Ok(Val::Num(Value::bool(alive)));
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
