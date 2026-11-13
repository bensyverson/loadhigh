//! Binary operators by the row the typed AST gives each node (04 ▸ 6;
//! design part 12 ▸ The typed AST 4): the operands' one type, a vector
//! row, a shift, an exact comparison of two integer types, or equality of
//! a non-numeric type. The row is read, never re-derived from the values.

use ldh_ir::ast::{self, BinaryOp, ExprKind, Operands, Type, WrapOp as IrWrap};
use ldh_syntax::ast as cst;
use ldh_tables::one_type::{self, WrapOp};
use ldh_tables::{ArithError, BinOp, SatOp, Value, shl, shr};

use crate::error::{DebugCheck, Fault, OverflowOp, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::{MISTYPED, Val};

/// The name a pattern binds, when it is a plain name.
pub fn binder<'a>(p: &cst::Pattern<'a>) -> Option<&'a str> {
    match p.shape() {
        cst::PatternShape::Path { path, subs: None } if path.len() == 1 => Some(path[0].text),
        _ => None,
    }
}

/// The ldh-tables operator for a syntax operator whose operands meet in one
/// type (04 ▸ 6; ldh-tables' one_type).
pub fn table_op(op: cst::BinOp) -> Option<BinOp> {
    use cst::BinOp as S;
    Some(match op {
        S::Add => BinOp::Add,
        S::Sub => BinOp::Sub,
        S::Mul => BinOp::Mul,
        S::Div => BinOp::Div,
        S::Rem => BinOp::Rem,
        S::Lt => BinOp::Lt,
        S::Le => BinOp::Le,
        S::Gt => BinOp::Gt,
        S::Ge => BinOp::Ge,
        S::Eq => BinOp::Eq,
        S::Ne => BinOp::Ne,
        S::BitAnd => BinOp::BitAnd,
        S::BitOr => BinOp::BitOr,
        S::BitXor => BinOp::BitXor,
        _ => return None,
    })
}

fn wrap_op(w: IrWrap) -> WrapOp {
    match w {
        IrWrap::Add => WrapOp::Add,
        IrWrap::Sub => WrapOp::Sub,
        IrWrap::Mul => WrapOp::Mul,
    }
}

/// `x op y` in their one type (ldh-tables' one_type), an overflow the
/// debug check that names `op` and both operands.
fn checked(op: BinOp, x: Value, y: Value, at: &str) -> R<Value> {
    one_type::binop(op, x, y).map_err(|e| overflowed(op, x, y, e, at))
}

/// The fault for `e`, an error from `a op b`: an overflow is
/// [`DebugCheck::Overflow`] naming them, any other error is
/// [`Fault::arith`]'s.
#[inline(never)]
pub fn overflowed(op: BinOp, a: Value, b: Value, e: ArithError, at: &str) -> Fault {
    let op = match op {
        BinOp::Add => OverflowOp::Add,
        BinOp::Sub => OverflowOp::Sub,
        BinOp::Mul => OverflowOp::Mul,
        BinOp::Div => OverflowOp::Div,
        _ => return Fault::arith(e, at),
    };
    overflow_fault(op, a, b.raw(), e, at)
}

/// The fault for `e`, an error from `a op b` (`b` 0 for unary `-`).
pub fn overflow_fault(op: OverflowOp, a: Value, b: i64, e: ArithError, at: &str) -> Fault {
    match e {
        ArithError::Overflow { wrapped } => DebugCheck::Overflow {
            op,
            ty: a.ty(),
            a: a.raw(),
            b,
            wrapped: wrapped.raw(),
        }
        .into(),
        e => Fault::arith(e, at),
    }
}

/// The operator on two numbers of one row, by which operator it is.
fn scalar_op(op: BinaryOp, x: Value, y: Value, at: &str) -> R<Value> {
    let arith = |e| Fault::arith(e, at);
    match op {
        BinaryOp::Arith(b) => checked(b, x, y, at),
        BinaryOp::Wrap(w) => one_type::wrapping(wrap_op(w), x, y).map_err(arith),
        BinaryOp::Sat(s) => one_type::saturating(s, x, y).map_err(arith),
        _ => Err(Unsupported::new("an operator row the interpreter does not run yet", at).into()),
    }
}

/// `v << n` or `v >> n` in the value's type, the count never masked, and a
/// count at or past the width giving 0, or the sign for `>>` (04 ▸ 6,
/// shifts; rulings ▸ Fiftieth round 9).
pub fn shift(left: bool, x: Value, count: i64, at: &str) -> R<Value> {
    let n = u32::try_from(count).map_err(|_| Unsupported::new("a negative shift count", at))?;
    Ok(if left { shl(x, n) } else { shr(x, n) })
}

impl<'a> Exec<'_, 'a> {
    /// `a op b`. Only the left operand is evaluated here, since a
    /// right-nested chain stacks this frame once per level (`binary_rest`).
    pub(crate) fn binary(&mut self, e: &'a ast::Expr, env: &mut Env<'a>, base: usize) -> R<Val> {
        let ExprKind::Binary { lhs, .. } = &e.kind else {
            unreachable!("value sends only binary nodes")
        };
        if let ExprKind::Binary { .. } = lhs.kind {
            return self.left_chain(e, env, base);
        }
        let l = self.value(lhs, env, base)?;
        self.binary_rest(e, l, env, base)
    }

    /// A left-nested chain (`a + b - c`, any operators), folded in a loop,
    /// leftmost operand first, so that the checker's longest sum stacks one
    /// level rather than one per term (review rv25 F1: its depth left
    /// nothing for the `emit`s around it).
    fn left_chain(&mut self, e: &'a ast::Expr, env: &mut Env<'a>, base: usize) -> R<Val> {
        let mut spine = vec![e];
        let mut lhs = e;
        while let ExprKind::Binary { lhs: inner, .. } = &lhs.kind {
            lhs = inner;
            if let ExprKind::Binary { .. } = lhs.kind {
                spine.push(lhs);
            }
        }
        let mut l = self.value(lhs, env, base)?;
        while let Some(b) = spine.pop() {
            l = self.binary_rest(b, l, env, base)?;
        }
        Ok(l)
    }

    fn binary_rest(&mut self, e: &'a ast::Expr, l: Val, env: &mut Env<'a>, base: usize) -> R<Val> {
        let ExprKind::Binary { op, rhs, .. } = &e.kind else {
            unreachable!("binary_rest takes only binary nodes")
        };
        // `&&` and `||` short-circuit, left to right (04 ▸ 6).
        if let BinaryOp::And | BinaryOp::Or = op {
            let at = self.text(&e.origin);
            let lt = l.truth(at)?;
            if lt == (*op == BinaryOp::Or) {
                return Ok(Val::Num(Value::bool(lt)));
            }
            let r = self.rhs(rhs, env, base)?.truth(at)?;
            return Ok(Val::Num(Value::bool(r)));
        }
        let r = self.rhs(rhs, env, base)?;
        self.operate(e, l, r)
    }

    /// A binary operator's right operand, weighed for the frames a
    /// right-nested chain stacks (depth.rs).
    fn rhs(&mut self, rhs: &'a ast::Expr, env: &mut Env<'a>, base: usize) -> R<Val> {
        self.deeper(crate::depth::RHS_WEIGHT, self.text(&rhs.origin))?;
        let out = self.value(rhs, env, base);
        self.shallower(crate::depth::RHS_WEIGHT);
        out
    }

    /// `l op r`, the operands of `e`, once both are evaluated, by the row
    /// `e` holds. Out of `binary`'s frame, which a left-nested sum stacks
    /// once per term.
    #[inline(never)]
    fn operate(&self, e: &'a ast::Expr, l: Val, r: Val) -> R<Val> {
        let ExprKind::Binary {
            op, operands, lhs, ..
        } = &e.kind
        else {
            unreachable!("operate takes only binary nodes")
        };
        let at = self.text(&e.origin);
        let op = *op;
        match (operands, l, r) {
            (Operands::Scalar(s), l, r) => {
                scalar_op(op, l.num(*s, at)?, r.num(*s, at)?, at).map(Val::Num)
            }
            (Operands::Compare { lhs: a, rhs: b }, l, r) => {
                scalar_op(op, l.num(*a, at)?, r.num(*b, at)?, at).map(Val::Num)
            }
            (Operands::Shift { value, count }, l, r) => {
                let left = op == BinaryOp::Shl;
                if !left && op != BinaryOp::Shr {
                    return Err(Unsupported::new(MISTYPED, at).into());
                }
                let n = r.num(*count, at)?.raw();
                shift(left, l.num(*value, at)?, n, at).map(Val::Num)
            }
            (Operands::Vector(_), Val::Vec2(ax, ay), Val::Vec2(bx, by)) => match op {
                BinaryOp::Arith(b @ (BinOp::Eq | BinOp::Ne)) => {
                    let same = ax == bx && ay == by;
                    Ok(Val::Num(Value::bool(same == (b == BinOp::Eq))))
                }
                _ => Ok(Val::Vec2(
                    scalar_op(op, ax, bx, at)?,
                    scalar_op(op, ay, by, at)?,
                )),
            },
            (Operands::VectorScalar(_, s), l, r) => {
                // The vector is the side whose type is one; `16 * d` keeps
                // its written order.
                if matches!(lhs.ty, Type::V2 | Type::Vel2) {
                    let (Val::Vec2(x, y), k) = (l, r.num(*s, at)?) else {
                        return Err(Unsupported::new(MISTYPED, at).into());
                    };
                    Ok(Val::Vec2(
                        scalar_op(op, x, k, at)?,
                        scalar_op(op, y, k, at)?,
                    ))
                } else {
                    let (k, Val::Vec2(x, y)) = (l.num(*s, at)?, r) else {
                        return Err(Unsupported::new(MISTYPED, at).into());
                    };
                    Ok(Val::Vec2(
                        scalar_op(op, k, x, at)?,
                        scalar_op(op, k, y, at)?,
                    ))
                }
            }
            (Operands::Equality(_), l, r) => self.equality(op, l, r, at),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }

    /// `l == r` or `l != r` on two values of one non-numeric type: a
    /// reference compares as it reads now, so one to a freed or reused slot
    /// equals `none`; a tag or handle by its value.
    fn equality(&self, op: BinaryOp, l: Val, r: Val, at: &str) -> R<Val> {
        let eq = match op {
            BinaryOp::Arith(BinOp::Eq) => true,
            BinaryOp::Arith(BinOp::Ne) => false,
            _ => return Err(Unsupported::new(MISTYPED, at).into()),
        };
        let same = match (l, r) {
            (Val::Actor(x), Val::Actor(y)) => self.world.present(x)? == self.world.present(y)?,
            (Val::Num(x), Val::Num(y)) if x.ty() == y.ty() => x.raw() == y.raw(),
            _ => {
                return Err(
                    Unsupported::new("an equality the interpreter does not run yet", at).into(),
                );
            }
        };
        Ok(Val::Num(Value::bool(same == eq)))
    }
}

/// `x op= e` on a scalar place, exactly `x = x op e` (04 ▸ 6, compound
/// assignment; rulings ▸ Fifty-second round 4 (7)): `e` arrives in the
/// type the typed AST gave the rewrite's operator, and an overflow is the
/// debug check `x op e` would give.
pub fn compound_scalar(op: cst::BinOp, x: Value, e: Value, at: &str) -> R<Value> {
    use cst::BinOp as S;
    let fault = |err| Fault::arith(err, at);
    match op {
        S::SatAdd => one_type::compound_saturating(SatOp::Add, x, e).map_err(fault),
        S::SatSub => one_type::compound_saturating(SatOp::Sub, x, e).map_err(fault),
        S::WrapAdd => one_type::compound_wrapping(WrapOp::Add, x, e).map_err(fault),
        S::WrapSub => one_type::compound_wrapping(WrapOp::Sub, x, e).map_err(fault),
        S::WrapMul => one_type::compound_wrapping(WrapOp::Mul, x, e).map_err(fault),
        _ => {
            let t = table_op(op).ok_or_else(|| Unsupported::new("a compound operator", at))?;
            one_type::compound(t, x, e).map_err(|err| overflowed(t, x, e, err, at))
        }
    }
}
