//! `operands` for shifts (04 §6 ▸ Shifts): the value's type, any unsigned
//! count, a constant count (a literal, a fold of literals, a typed or
//! untyped top-level `let`) below the width and keeping a literal's shift
//! exact (Revision 77), a literal shifted by a count that is no constant
//! D-ANNOTATION-NEEDED, its remedy naming the place's type where the shift
//! goes straight into one.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Operands, Origin, Type};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::Scalar;

use super::decls::int_ty;
use super::literal::const_of;
use super::operands::{At, unknown};
use super::operands_pair::{as_integer, binary_op, node};
use super::report::{Expected, Repair, Shape};
use super::{Elab, Lit, Reported, Site, Val, Want, Work};

impl<'a> Elab<'a, '_> {
    /// `l << r` or `l >> r`.
    #[inline(never)]
    pub(super) fn shift(&mut self, at: &At, l: Val, r: Val) -> Val {
        if let Some(why) = unknown(&l, &r) {
            return Val::unknown(at.whole, why);
        }
        // `none` is no value to shift, and no fixed-point literal.
        if let Val::Lit {
            lit: Lit::None,
            origin,
        } = l
        {
            return self.shifted_none(at, origin);
        }
        // Nor is one among an `if`'s literal values (review rv64b F5).
        if let Val::Pending(_) = &l {
            let place = format!("operand of {}", at.text);
            let remedy = crate::none_operand::NONE_AS_INTEGER;
            if let Some(why) = self.refuse_nones(&l, ("an integer", &place), remedy) {
                return Val::unknown(at.whole, why);
            }
        }
        let shl = at.op == SOp::Shl;
        // A constant count keeps a literal's shift exact (04 §6 ▸ Shifts,
        // Revision 77): a typed one is its value here.
        let r = match r {
            Val::Typed(e) if l.waiting() => match self.constant_value(&e) {
                Some(n) => Val::Lit {
                    lit: Lit::Int(n),
                    origin: e.origin,
                },
                None => Val::Typed(e),
            },
            r => r,
        };
        match (l, r) {
            // Two integer literals: exact.
            (Val::Lit { lit: a, .. }, Val::Lit { lit: b, origin: no })
                if a.int().is_some() && b.int().is_some() =>
            {
                let (x, n) = (a.int().unwrap_or(0), b.int().unwrap_or(0));
                self.fold_shift(at, shl, x, (n, no))
            }
            // An `if` of integer literals is a literal (rulings ▸
            // Fifty-ninth round 4): each value shifted.
            // A value set, or an `if` holding one: each value shifted into
            // a value set (operands_set.rs).
            (x, Val::Lit { lit: b, origin: no })
                if b.int().is_some()
                    && x.holds_set()
                    && super::operands::literals(&x)
                        .iter()
                        .all(|l| l.int().is_some()) =>
            {
                self.shift_set(at, x, (b.int().unwrap_or(0), no))
            }
            (Val::Pending(p), Val::Lit { lit: b, origin: no })
                if b.int().is_some()
                    && super::work::PendingIf::literals_of(&p.then, &p.otherwise)
                        .iter()
                        .all(|l| l.int().is_some()) =>
            {
                let n = b.int().unwrap_or(0);
                let mut leaf = |s: &mut Self, a: Lit, _: Origin| {
                    s.fold_shift(at, shl, a.int().unwrap_or(0), (n, no))
                };
                self.map_pending(*p, at.whole, &mut leaf)
            }
            (l, r) if l.waiting() => self.literal_shifted(at, l, r),
            (Val::Typed(l), r) => self.typed_shift(at, l, r),
            (l, r) => self.poisoned(at, &l, &r),
        }
    }

    /// The value of `e` where it is a constant count: a constant (a fold
    /// of literals) or a typed top-level `let` const_values.rs folds.
    pub(super) fn constant_value(&self, e: &Typed) -> Option<i64> {
        match &e.kind {
            TKind::Const(v) if matches!(e.ty, Type::Scalar(s) if s.integer()) => Some(v.raw()),
            TKind::Name(ldh_ir::ast::Name::Global(g)) => self.decls.constant(*g),
            _ => None,
        }
    }

    /// Integer literal `x` shifted by constant `n` (at `no`): exact.
    fn fold_shift(&mut self, at: &At, shl: bool, x: i64, (n, no): (i64, Origin)) -> Val {
        if n < 0 {
            let why = self.negative_shift_count(at, no);
            return Val::unknown(at.whole, why);
        }
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let v = if shl {
            // Exact: refused only past 64 bits (04 §6 ▸ Shifts, Revision
            // 71), so `0 << 70` is 0 and `-1 << 63` is i64's least value.
            match x {
                0 => Some(0),
                _ if n >= 64 => None,
                _ => i64::try_from(i128::from(x) << n).ok(),
            }
        } else {
            Some(x.checked_shr(n).unwrap_or(if x < 0 { -1 } else { 0 }))
        };
        match v {
            Some(v) => Val::Lit {
                lit: Lit::Int(v),
                origin: at.whole,
            },
            None => {
                let why = self.literal_overflow(at.whole);
                Val::unknown(at.whole, why)
            }
        }
    }

    /// A literal value shifted by a count that is not a literal: its type
    /// must be written (rulings ▸ Fifty-first round 7 and 10).
    fn literal_shifted(&mut self, at: &At, l: Val, r: Val) -> Val {
        // A count that is an `if` of literals is no constant.
        let r = match r {
            Val::Pending(_) | Val::Set(_) => self.settle(r),
            r => r,
        };
        if let Val::Unknown { why, .. } = r {
            return Val::unknown(at.whole, why);
        }
        let origin = l.origin();
        let lits = super::operands::literals(&l);
        let fixed = lits.iter().any(|l| l.int().is_none());
        // An integer literal by a literal count that is no integer
        // (`1 << 1.5`; an integer count was folded): the value takes its
        // default, and the count is refused as a typed value's is.
        if !fixed && matches!(r, Val::Lit { .. }) {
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
            self.shifted_type(at, &lits)
        };
        let operand = match &l {
            Val::Pending(_) | Val::Set(_) => format!("({name})"),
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
        // Reported at the operand as written, parentheses and all.
        let shown = self.parenthesized_origin(origin);
        let d = self
            .catalog(
                Code::AnnotationNeeded,
                shown,
                &[("name", self.text(shown)), ("why", &why), ("example", "")],
            )
            .with_remedy(remedy);
        let why = self.report(d);
        // A signed count is a mistake of its own (rulings ▸ Fifty-first
        // round 7), so a literal shifted by one draws both.
        if let Val::Typed(e) = &r
            && let Type::Scalar(s) = e.ty
            && s.integer()
            && s.signed()
        {
            self.signed_count(at, e, s);
        }
        Val::unknown(at.whole, why)
    }

    /// The type a shifted literal of values `lits` is to be written in: the
    /// integer place the shift goes straight into, where it holds them (a
    /// complemented literal flipped within it), else the smallest type
    /// holding them (04 §6 ▸ Shifts, rulings ▸ Fifty-second round 5).
    fn shifted_type(&self, at: &At, lits: &[Lit]) -> &'static str {
        // A fixed-point place: no integer goes into it implicitly (rulings
        // ▸ Fifty-ninth round 2), and 04 §6 shifts fixed point, so the
        // literal is written in the place's type where it holds them.
        if let Some((o, s)) = self.shift_place
            && o == at.whole
            && s.fixed()
        {
            let holds = |l: &Lit| {
                l.int()
                    .and_then(|v| v.checked_mul(256))
                    .is_some_and(|r| (s.lo()..=s.hi()).contains(&r))
            };
            if lits.iter().all(holds) {
                return s.name();
            }
        } else if let Some((o, s)) = self.shift_place
            && o == at.whole
        {
            let ty = int_ty(s);
            let holds = |l: &Lit| match l {
                Lit::Not(x) if lits.len() == 1 => {
                    ty.holds(!*x) || ty.holds(crate::complement::flipped(!*x, ty))
                }
                l => l.int().is_some_and(|v| ty.holds(v)),
            };
            if lits.iter().all(holds) {
                return s.name();
            }
        }
        super::if_expr::ints_holding(lits, false).map_or("i32", Scalar::name)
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
            Val::Pending(_) | Val::Set(_) => {
                // A `none` among the count's values is no count (review
                // rv64b F5), worded as a plain `none` count is.
                let place = format!("count of {}", at.text);
                let remedy = crate::none_operand::NONE_AS_COUNT;
                if let Some(why) = self.refuse_nones(&r, ("an unsigned integer", &place), remedy) {
                    return Val::unknown(at.whole, why);
                }
                let r = self.settle(r);
                return self.typed_shift(at, l, r);
            }
            // A constant count is judged by its value alone, below the
            // width (04 §6 Revision 77), so a negative one of a signed type
            // is reported once.
            Val::Typed(e) => match self.constant_value(&e) {
                Some(n) if !(0..i64::from(value.bits())).contains(&n) => {
                    let why = self.count_past_width(at, e.origin, value, n);
                    return Val::unknown(at.whole, why);
                }
                Some(n) if matches!(e.ty, Type::Scalar(s) if s.signed()) => {
                    let s = super::literal::int_holding(n, true).unwrap_or(Scalar::U8);
                    match const_of(n, s, e.origin) {
                        Val::Typed(e) => e,
                        _ => unreachable!("a constant"),
                    }
                }
                _ => match self.count(at, e) {
                    Ok(e) => e,
                    Err(why) => return Val::unknown(at.whole, why),
                },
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
            // Worded as constant_ops.rs ▸ shift_count words it.
            _ => {
                let place = format!("count of {}", at.text);
                let got = self.decls.name(&e.ty);
                let d = self
                    .catalog(
                        Code::TypeMismatch,
                        e.origin,
                        &[
                            ("want", "an unsigned integer"),
                            ("place", &place),
                            ("got", &got),
                            ("expr", self.text(e.origin)),
                        ],
                    )
                    .with_remedy("write an unsigned integer count");
                Err(self.report(d))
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
        let src = self.files[at.whole.file.0 as usize].source();
        // A parenthesized count is written with its parentheses, which make
        // it tight; the text before it stops where they start. It is
        // reported and named as written, and is no name to make unsigned
        // (review rv55 F6).
        let shown = self.parenthesized_origin(e.origin);
        let written = self.text(shown);
        let before = crate::constant_ops::one_line(
            &src[at.whole.span.start as usize..shown.span.start as usize],
        );
        let operand = match Shape::of(&e.kind) {
            _ if shown.span != e.origin.span => written.to_owned(),
            Shape::Tight => written.to_owned(),
            _ => format!("({written})"),
        };
        let operand = crate::constant_ops::one_line(&operand);
        let or = if matches!(e.kind, TKind::Name(_)) && shown.span == e.origin.span {
            format!("make {written} unsigned")
        } else {
            "use an unsigned count".to_owned()
        };
        let place = format!("count of {}", at.text);
        let d = self
            .catalog(
                Code::TypeMismatch,
                shown,
                &[
                    ("want", "an unsigned integer"),
                    ("place", &place),
                    ("got", s.name()),
                    ("expr", written),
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
        let origin = self.parenthesized_origin(origin);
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

    /// D-LITERAL-RANGE at count `count`, negative, of a literal shifted.
    fn negative_shift_count(&mut self, at: &At, count: Origin) -> Reported {
        let count = self.parenthesized_origin(count);
        let d = self
            .catalog_also(
                Code::LiteralRange,
                count,
                &[
                    ("value", self.text(count)),
                    ("ty", "a shift count"),
                    ("place", self.text(at.whole)),
                ],
            )
            .with_remedy("use a count of 0 or more");
        self.report(d)
    }
}
