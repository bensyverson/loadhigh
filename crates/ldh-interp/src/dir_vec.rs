//! A `Dir` in arithmetic is a unit `v2` (03 ▸ Enums; 04 §6): `pos + d`,
//! `d + d`, `d * 16`, `16 * d`, `d / 2`, and `+%`, `-%`, `*%`, `+|`, `-|`
//! by their plain operators' vector rows (rulings ▸ Fifty-third round 1
//! and 5).
//!
//! A `Dir` is held as its `u8` tag (eval.rs ▸ enum_member), which no value
//! tells from a `u8`: `Dir.down * 2` and a `u8` 2 times 2 hold the same
//! operands. So the checker's type of the operand decides, never the value.

use ldh_check::ty::Ty;
use ldh_syntax::ast::{self, AssignStmt, BinExpr, Expr};
use ldh_tables::{Scalar, Value};

use crate::exec::Exec;
use crate::value::Val;

/// The built-in enum that is a unit `v2` in arithmetic; a program's own
/// `Dir` is D-SHADOWS-BUILTIN, so the name is the built-in's.
const DIR: &str = "Dir";

/// Whether 04 §6 makes a `Dir` operand of `op` a unit `v2`: `+` and `-`
/// beside a vector or a `Dir`, `*` and `/` beside a scalar, and the
/// wrapping and saturating operators by their plain operators' rows
/// (04 Revision 88; ldh-check types `d *% 16` a `v2` too). A
/// comparison compares tags, and no other operator has a `Dir` row.
fn makes_a_vector(op: ast::BinOp) -> bool {
    use ast::BinOp as S;
    matches!(
        op,
        S::Add
            | S::Sub
            | S::Mul
            | S::Div
            | S::WrapAdd
            | S::WrapSub
            | S::WrapMul
            | S::SatAdd
            | S::SatSub
    )
}

/// The unit vector member `m` of `Dir` points along, screen `y` growing
/// down (04 ▸ Byte angles: "the screen's y grows downward").
fn unit(m: &str) -> Option<(i64, i64)> {
    Some(match m {
        "up" => (0, -1),
        "down" => (0, 1),
        "left" => (-1, 0),
        "right" => (1, 0),
        _ => return None,
    })
}

impl<'a> Exec<'_, 'a> {
    /// The operands of `b`, `l` and `r`, each one the checker typed a
    /// `Dir` made its unit `v2` under an operator that makes it one.
    #[inline(never)]
    pub(crate) fn dir_operands(
        &self,
        b: BinExpr<'a>,
        op: ast::BinOp,
        l: Val<'a>,
        r: Val<'a>,
    ) -> (Val<'a>, Val<'a>) {
        if !makes_a_vector(op) {
            return (l, r);
        }
        let l = match b.lhs() {
            Some(o) => self.dir_operand(o, l),
            None => l,
        };
        let r = match b.rhs() {
            Some(o) => self.dir_operand(o, r),
            None => r,
        };
        (l, r)
    }

    /// The right side `v` of compound assignment `a`, `x op= e`, as `x op
    /// e` takes it: `pos += d` is `pos = pos + d` (04 ▸ 6).
    #[inline(never)]
    pub(crate) fn dir_compound_value(
        &self,
        a: AssignStmt<'a>,
        op: ast::BinOp,
        v: Val<'a>,
    ) -> Val<'a> {
        match a.value() {
            Some(e) if makes_a_vector(op) => self.dir_operand(e, v),
            _ => v,
        }
    }

    /// Operand `o`, of value `v`, as a unit `v2` of `px` components (a
    /// `v2`'s) where the checker typed it a `Dir`, or a `Dir?` holding one;
    /// any other value is `v`.
    pub(crate) fn dir_operand(&self, o: Expr<'a>, v: Val<'a>) -> Val<'a> {
        let Val::Num(tag) = v else { return v };
        let is_dir = |t: &Ty| matches!(t, Ty::Enum(n) if n == DIR);
        let typed_dir = match self.ty(o.syntax()) {
            Some(Ty::Optional(inner)) => is_dir(inner),
            Some(t) => is_dir(t),
            None => false,
        };
        if !typed_dir {
            return v;
        }
        let member = self
            .model
            .program
            .symbols
            .enums
            .get(DIR)
            .and_then(|m| usize::try_from(tag.raw()).ok().and_then(|i| m.get(i)));
        match member.and_then(|m| unit(m)) {
            Some((x, y)) => {
                let px = |c: i64| Value::new(c << Scalar::Px.frac(), Scalar::Px);
                Val::Vec2(px(x), px(y))
            }
            None => v,
        }
    }
}
