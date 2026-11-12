//! `operands` on literals alone (04:82: exact within 64 bits, a fixed-point
//! fold an exact fraction, a saturating one in the smallest type both
//! literals fit; a comparison a `bool`), and shifts (04 §6 ▸ Shifts: the
//! value's type, any unsigned count, a constant count below the width, a
//! literal shifted by a count that is no constant D-ANNOTATION-NEEDED).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Operands, Origin, Type};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::{BinOp, SatOp, Scalar, Value, one_type};

use super::exact::{self, FoldError, Ratio};
use super::literal::const_of;
use super::operands::{At, unknown};
use super::operands_pair::{as_integer, binary_op, node};
use super::report::{Expected, Repair, Shape};
use super::{Elab, Lit, Reported, Site, Val, Want, Work};

impl<'a> Elab<'a, '_> {
    /// Two literals `a` and `b` under `at`.
    #[inline(never)]
    pub(super) fn fold(&mut self, at: &At, (a, ao): (Lit, Origin), (b, bo): (Lit, Origin)) -> Val {
        let lit = |lit, origin| Val::Lit { lit, origin };
        if a == Lit::None || b == Lit::None {
            let (l, r) = (self.settle(lit(a, ao)), self.settle(lit(b, bo)));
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

    /// `l << r` or `l >> r`.
    #[inline(never)]
    pub(super) fn shift(&mut self, at: &At, l: Val, r: Val) -> Val {
        if let Some(why) = unknown(&l, &r) {
            return Val::unknown(at.whole, why);
        }
        let shl = at.op == SOp::Shl;
        match (l, r) {
            // Two integer literals: exact.
            (Val::Lit { lit: a, origin }, Val::Lit { lit: b, .. })
                if a.int().is_some() && b.int().is_some() =>
            {
                let (x, n) = (a.int().unwrap_or(0), b.int().unwrap_or(0));
                self.fold_shift(at, shl, (x, origin), n)
            }
            (l, r) if l.waiting() => self.literal_shifted(at, l, r),
            (Val::Typed(l), r) => self.typed_shift(at, l, r),
            (l, r) => self.poisoned(at, &l, &r),
        }
    }

    fn fold_shift(&mut self, at: &At, shl: bool, (x, origin): (i64, Origin), n: i64) -> Val {
        if n < 0 {
            let why = self.negative_shift_count(at, n);
            return Val::unknown(at.whole, why);
        }
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let v = if shl {
            2i64.checked_pow(n).and_then(|p| x.checked_mul(p))
        } else {
            Some(x.checked_shr(n).unwrap_or(if x < 0 { -1 } else { 0 }))
        };
        match v {
            Some(v) => Val::Lit {
                lit: Lit::Int(v),
                origin: at.whole,
            },
            None => {
                let _ = origin;
                let why = self.literal_overflow(at.whole);
                Val::unknown(at.whole, why)
            }
        }
    }

    /// A literal value shifted by a count that is not a literal: its type
    /// must be written (rulings ▸ Fifty-first round 7 and 10).
    fn literal_shifted(&mut self, at: &At, l: Val, r: Val) -> Val {
        let r = match r {
            Val::Lit { .. } | Val::Pending(_) => self.settle(r),
            r => r,
        };
        if let Val::Unknown { why, .. } = r {
            return Val::unknown(at.whole, why);
        }
        // A pending `if` of literals by a constant count: its default type.
        let constant = matches!(&r, Val::Typed(e) if matches!(e.kind, TKind::Const(_)));
        if constant && matches!(l, Val::Pending(_)) {
            let l = self.settle(l);
            return self.shift(at, l, r);
        }
        let origin = l.origin();
        let lits = match &l {
            Val::Lit { lit, .. } => vec![*lit],
            Val::Pending(p) => super::work::PendingIf::literals_of(&p.then, &p.otherwise),
            _ => Vec::new(),
        };
        let fixed = lits.iter().any(|l| l.int().is_none());
        if !fixed && constant {
            // A typed constant count (a saturating fold): judged as typed.
            let l = self.settle(l);
            return self.shift(at, l, r);
        }
        let name = self.text(origin);
        let whole = self.text(at.whole);
        let why = if fixed {
            format!("{whole} shifts a fixed-point literal, whose raw bits depend on its type")
        } else {
            format!("{whole} shifts it by a count that is not a constant")
        };
        let ty = if fixed {
            let past_fx = lits
                .iter()
                .filter_map(|l| l.ratio())
                .any(|r| !r.fixed().fits(Scalar::Fx));
            if past_fx { "px" } else { "fx" }
        } else {
            super::if_expr::ints_holding(&lits, false).map_or("i32", Scalar::name)
        };
        let operand = match &l {
            Val::Pending(_) => format!("({name})"),
            _ if self.is_operation(origin) => format!("({name})"),
            _ => name.to_owned(),
        };
        let src = self.files[at.whole.file.0 as usize].source();
        let before = src[at.whole.span.start as usize..origin.span.start as usize].trim_start();
        let after = src[origin.span.end as usize..at.whole.span.end as usize].trim_end();
        let before = before.trim_end_matches('(');
        let after = after.trim_start_matches(')');
        let remedy = format!(
            "write the literal's type: {before}({operand} as {ty}){after}; bits shifted past that \
             type's width are dropped"
        );
        let d = self
            .catalog(
                Code::AnnotationNeeded,
                origin,
                &[("name", name), ("why", &why), ("example", "")],
            )
            .with_remedy(remedy);
        let why = self.report(d);
        Val::unknown(at.whole, why)
    }

    /// Whether the source at `origin` is an operation, which a cast
    /// parenthesizes.
    fn is_operation(&self, origin: Origin) -> bool {
        let t = self.text(origin);
        t.trim_start_matches('-')
            .contains([' ', '+', '*', '/', '%', '&', '|', '^', '<', '>'])
    }

    fn typed_shift(&mut self, at: &At, l: Typed, r: Val) -> Val {
        if let Some(inner) = super::fit_typed::chained_value(&l.ty) {
            let site = Site::operand(&at.text, at.misuse());
            let why = self.optional_result(l.origin, inner, &site);
            return Val::unknown(at.whole, why);
        }
        let l = as_integer(l);
        let Type::Scalar(value) = l.ty else {
            let why = self.not_an_integer(&at.text, &l);
            return Val::unknown(at.whole, why);
        };
        if value == Scalar::Bool {
            let why = self.not_an_integer(&at.text, &l);
            return Val::unknown(at.whole, why);
        }
        let count = match r {
            Val::Lit { lit, origin } => match lit.int() {
                Some(n) => {
                    if !(0..i64::from(value.bits())).contains(&n) {
                        let why = self.count_past_width(at, origin, value, n);
                        return Val::unknown(at.whole, why);
                    }
                    let s = super::literal::int_holding(n, true).unwrap_or(Scalar::U8);
                    match const_of(n, s, origin) {
                        Val::Typed(e) => e,
                        _ => unreachable!("a constant"),
                    }
                }
                None => {
                    let v = Val::Lit { lit, origin };
                    let r = self.fit(v, &Want::Unsigned(Site::shift_count(&at.text)));
                    return match r {
                        Val::Unknown { why, .. } => Val::unknown(at.whole, why),
                        r => self.typed_shift(at, l, r),
                    };
                }
            },
            Val::Pending(_) => {
                let r = self.settle(r);
                return self.typed_shift(at, l, r);
            }
            Val::Typed(e) => match self.count(at, e) {
                Ok(e) => e,
                Err(why) => return Val::unknown(at.whole, why),
            },
            Val::Unknown { why, .. } => return Val::unknown(at.whole, why),
        };
        let Type::Scalar(c) = count.ty else {
            unreachable!("an integer count")
        };
        let row = Operands::Shift { value, count: c };
        let ty = l.ty.clone();
        Val::Typed(node(at, binary_op(at.op), row, ty, (l, count)))
    }

    /// A typed count: any unsigned integer; a constant one below the
    /// value's width.
    fn count(&mut self, at: &At, e: Typed) -> Result<Typed, Reported> {
        let e = as_integer(e);
        match e.ty {
            Type::Scalar(s) if s.integer() && !s.signed() => Ok(e),
            Type::Scalar(s) if s.integer() => Err(self.signed_count(at, &e, s)),
            Type::Scalar(s) if s.fixed() => {
                let site = Site::shift_count(&at.text);
                let got = Work::Known(e.ty.clone());
                Err(self.mismatch(
                    Expected::Unsigned,
                    &got,
                    e.origin,
                    &site,
                    (Repair::Rounded(Scalar::U8), Shape::of(&e.kind)),
                ))
            }
            _ => {
                let site = Site::shift_count(&at.text);
                let got = Work::Known(e.ty.clone());
                Err(self.mismatch(
                    Expected::Unsigned,
                    &got,
                    e.origin,
                    &site,
                    (Repair::Convert, Shape::of(&e.kind)),
                ))
            }
        }
    }

    /// D-TYPE-MISMATCH at count `e`, of signed type `s`, worded as
    /// constant_ops.rs ▸ signed_shift_count words it.
    fn signed_count(&mut self, at: &At, e: &Typed, s: Scalar) -> Reported {
        let unsigned = match s.bits() {
            8 => Scalar::U8,
            16 => Scalar::U16,
            _ => Scalar::U32,
        };
        let text = self.text(e.origin);
        let src = self.files[at.whole.file.0 as usize].source();
        let before = src[at.whole.span.start as usize..e.origin.span.start as usize].trim();
        let operand = match Shape::of(&e.kind) {
            Shape::Tight => text.to_owned(),
            _ => format!("({text})"),
        };
        let or = if matches!(e.kind, TKind::Name(_)) {
            format!("make {text} unsigned")
        } else {
            "use an unsigned count".to_owned()
        };
        let place = format!("count of {}", at.text);
        let d = self
            .catalog(
                Code::TypeMismatch,
                e.origin,
                &[
                    ("want", "an unsigned integer"),
                    ("place", &place),
                    ("got", s.name()),
                    ("expr", text),
                ],
            )
            .with_remedy(format!(
                "{before} ({operand} as {unsigned}) (interpreter-checked), or {or}"
            ));
        self.report(d)
    }

    /// D-LITERAL-RANGE at constant count `n` (at `origin`), at or past the
    /// width of `value`, or negative.
    fn count_past_width(&mut self, at: &At, origin: Origin, value: Scalar, n: i64) -> Reported {
        let bits = i64::from(value.bits());
        let ty = format!("a shift count of {}", value.name());
        let max = (bits - 1).to_string();
        let article = if value.name().starts_with(['i', 'f']) {
            "an"
        } else {
            "a"
        };
        let left_over = if value.signed() && at.op == SOp::Shr {
            format!("only the sign of {article} {}", value.name())
        } else {
            format!("no bits of {article} {}", value.name())
        };
        let _ = n;
        let d = self
            .catalog(
                Code::LiteralRange,
                origin,
                &[
                    ("value", self.text(origin)),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", self.text(at.whole)),
                ],
            )
            .with_remedy(format!(
                "use a count from 0 to {max}: a shift by {bits} or more leaves {left_over}"
            ));
        self.report(d)
    }

    /// D-LITERAL-RANGE: a negative count of a literal shifted.
    fn negative_shift_count(&mut self, at: &At, n: i64) -> Reported {
        let value = n.to_string();
        let d = self
            .catalog_also(
                Code::LiteralRange,
                at.whole,
                &[
                    ("value", &value),
                    ("ty", "a shift count"),
                    ("place", self.text(at.whole)),
                ],
            )
            .with_remedy("use a count of 0 or more");
        self.report(d)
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
