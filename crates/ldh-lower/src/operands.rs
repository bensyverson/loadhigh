//! A binary operator's two operands, deeper tree first (patterns.md §1's
//! eight temporary bytes; Errata 24), and every operand of a block, for a
//! rewrite.

use ldh_ir::ast::{self, ExprKind};
use ldh_ir::lir::{Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// Both operands of a binary operator. The one with the deeper tree
    /// is computed first, so the other's temporary does not sit under its
    /// work (patterns.md §1's eight bytes; the operands are pure, so the
    /// order is not observable).
    pub(crate) fn operands(
        &mut self,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
    ) -> Result<(Operand, Operand), LowerError> {
        if depth(rhs) > depth(lhs) && depth(lhs) > 0 {
            let b = self.expr(rhs)?;
            Ok((self.expr(lhs)?, b))
        } else {
            let a = self.expr(lhs)?;
            Ok((a, self.expr(rhs)?))
        }
    }
}

/// How deep an expression's tree of computed parts is: 0 for a value read
/// as it is (a constant, a name, a field).
fn depth(e: &ast::Expr) -> u32 {
    match &e.kind {
        ExprKind::Binary { lhs, rhs, .. } => 1 + depth(lhs).max(depth(rhs)),
        ExprKind::Unary { operand, .. } => 1 + depth(operand),
        ExprKind::Convert { value, .. } => 1 + depth(value),
        ExprKind::Call(c) => {
            let arg = |a: &ast::Arg| match a {
                ast::Arg::Value(v) => depth(v),
                ast::Arg::Inout(_) => 0,
            };
            1 + c.args.iter().map(arg).max().unwrap_or(0)
        }
        ExprKind::Const(_) | ExprKind::Name(_) | ExprKind::Field { .. } | ExprKind::Member(_) => 0,
        _ => 1,
    }
}

/// Every operand of a block, for a rewrite.
pub(crate) fn operands_mut(b: &mut ldh_ir::lir::Block, f: &mut dyn FnMut(&mut Operand)) {
    fn cond(c: &mut Cond, f: &mut dyn FnMut(&mut Operand)) {
        match c {
            Cond::Truthy(o) => f(o),
            Cond::Compare { a, b, .. } => {
                f(a);
                f(b);
            }
            Cond::Button { .. } => {}
            Cond::Not(c) => cond(c, f),
        }
    }
    for op in &mut b.ops {
        match op {
            Op::Copy { dst, src } | Op::Cast { dst, src } => {
                f(dst);
                f(src);
            }
            Op::Bin { dst, a, b, .. } => {
                f(dst);
                f(a);
                f(b);
            }
            Op::Set { dst, cond: c } => {
                f(dst);
                cond(c, f);
            }
            Op::Spawn { args, ok, .. } => {
                for (_, o) in args {
                    f(o);
                }
                if let Some(o) = ok {
                    f(o);
                }
            }
            Op::Rand { dst, .. } | Op::Shift { dst, .. } | Op::RingPop { ok: dst, .. } => f(dst),
            Op::Addr { of, .. } => f(of),
            Op::LoadAt { dst, index, .. } => {
                f(dst);
                f(index);
            }
            Op::StoreAt { index, src, .. } => {
                f(index);
                f(src);
            }
            Op::SetTile {
                map, cx, cy, tile, ..
            } => {
                f(map);
                f(cx);
                f(cy);
                f(tile);
            }
            Op::ClearEdits { map } => f(map),
            Op::PropsAt { dst, map, cx, cy } | Op::TileAt { dst, map, cx, cy } => {
                f(dst);
                f(map);
                f(cx);
                f(cy);
            }
            _ => {}
        }
    }
    if let Term::If { cond: c, .. } = &mut b.term {
        cond(c, f);
    }
}
