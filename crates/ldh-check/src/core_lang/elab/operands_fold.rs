//! `operands` on literals alone (04:82: exact within 64 bits, a fixed-point
//! fold an exact fraction, a saturating one in the smallest type both
//! literals fit; a comparison a `bool`). Shifts are operands_shift.rs's.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::{BinOp, SatOp, Value, one_type};

use super::exact::{self, FoldError, Ratio};
use super::literal::const_of;
use super::operands::At;
use super::{Elab, Lit, Val};

impl<'a> Elab<'a, '_> {
    /// Two literals `a` and `b` under `at`.
    #[inline(never)]
    pub(super) fn fold(&mut self, at: &At, (a, ao): (Lit, Origin), (b, bo): (Lit, Origin)) -> Val {
        let lit = |lit, origin| Val::Lit { lit, origin };
        if a == Lit::None || b == Lit::None {
            // Each its default, the first refusal standing for the pair:
            // `none == none` is refused once.
            let l = self.settle(lit(a, ao));
            if let Val::Unknown { why, .. } = l {
                return Val::unknown(at.whole, why);
            }
            let r = self.settle(lit(b, bo));
            return self.arith(at, l, r);
        }
        if let (Some(x), Some(y)) = (a.int(), b.int()) {
            return self.fold_ints(at, x, y);
        }
        // A fixed-point literal is no integer to `%` or a bitwise operator.
        if at.bitwise() || at.op == SOp::Rem {
            let (wrong, l) = if a.int().is_none() { (ao, a) } else { (bo, b) };
            let typed = self.settle(lit(l, wrong));
            let why = match typed {
                Val::Typed(e) => self.not_an_integer(&at.text, &e),
                Val::Unknown { why, .. } => why,
                v => self.defect(v.origin(), "a literal left untyped".to_owned()),
            };
            return Val::unknown(at.whole, why);
        }
        let ratio = |l: Lit| l.int().map(Ratio::int).or_else(|| l.ratio());
        let (Some(x), Some(y), Some(op)) = (ratio(a), ratio(b), table_op(at.op)) else {
            // Past every type, or saturating fixed point: typed by default.
            let (l, r) = (self.settle(lit(a, ao)), self.settle(lit(b, bo)));
            return self.arith(at, l, r);
        };
        match exact::fold(op, x, y) {
            Some(Ok(r)) if at.compares() => bool_const(!r.is_zero(), at.whole),
            Some(Ok(r)) => lit(Lit::Exact(r), at.whole),
            Some(Err(FoldError::DivisionByZero)) => {
                let why = self.division_by_zero(at);
                Val::unknown(at.whole, why)
            }
            Some(Err(FoldError::Overflow)) | None => {
                let why = self.literal_overflow(at.whole);
                Val::unknown(at.whole, why)
            }
        }
    }

    fn fold_ints(&mut self, at: &At, x: i64, y: i64) -> Val {
        if let Some(op) = sat_op(at.op) {
            // In the smallest type both fit (rulings ▸ Fifty-first round 9).
            let Some(t) = super::if_expr::ints_holding(&[Lit::Int(x), Lit::Int(y)], false) else {
                let why = self.saturating_range(at);
                return Val::unknown(at.whole, why);
            };
            return match one_type::saturating(op, Value::new(x, t), Value::new(y, t)) {
                Ok(v) => const_of(v.raw(), t, at.whole),
                Err(_) => {
                    let why = self.saturating_range(at);
                    Val::unknown(at.whole, why)
                }
            };
        }
        if at.compares() {
            let holds = match at.op {
                SOp::Lt => x < y,
                SOp::Le => x <= y,
                SOp::Gt => x > y,
                SOp::Ge => x >= y,
                SOp::Eq => x == y,
                _ => x != y,
            };
            return bool_const(holds, at.whole);
        }
        let Some(arith) = crate::binary::arith_of(at.op) else {
            let why = self.defect(at.whole, "a literal fold of no operator".to_owned());
            return Val::unknown(at.whole, why);
        };
        match crate::ty::fold(arith, x, y) {
            Some(v) => Val::Lit {
                lit: Lit::Int(v),
                origin: at.whole,
            },
            None if matches!(at.op, SOp::Div | SOp::Rem) && y == 0 => {
                let why = self.division_by_zero(at);
                Val::unknown(at.whole, why)
            }
            None => {
                let why = self.literal_overflow(at.whole);
                Val::unknown(at.whole, why)
            }
        }
    }
}

fn bool_const(b: bool, origin: Origin) -> Val {
    Val::Typed(Typed {
        ty: Type::BOOL,
        origin,
        kind: TKind::Const(Value::bool(b)),
    })
}

fn sat_op(op: SOp) -> Option<SatOp> {
    match op {
        SOp::SatAdd => Some(SatOp::Add),
        SOp::SatSub => Some(SatOp::Sub),
        _ => None,
    }
}

/// The exact operator a fixed-point fold computes: wraps compute as their
/// plain operators on literals alone (04:82).
fn table_op(op: SOp) -> Option<BinOp> {
    Some(match op {
        SOp::Add | SOp::WrapAdd => BinOp::Add,
        SOp::Sub | SOp::WrapSub => BinOp::Sub,
        SOp::Mul | SOp::WrapMul => BinOp::Mul,
        SOp::Div => BinOp::Div,
        SOp::Lt => BinOp::Lt,
        SOp::Le => BinOp::Le,
        SOp::Gt => BinOp::Gt,
        SOp::Ge => BinOp::Ge,
        SOp::Eq => BinOp::Eq,
        SOp::Ne => BinOp::Ne,
        _ => return None,
    })
}
