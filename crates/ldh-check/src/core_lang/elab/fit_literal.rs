//! A literal meeting its want (part 12 ▸ Typing, Literals; 04 §6's
//! literal rows): given the place's type and rounded, or refused with
//! D-LITERAL-RANGE, W-INEXACT-LITERAL's warning or D-TYPE-MISMATCH. Under
//! `Integer` or `Unsigned` an integer takes the smallest type of that kind
//! holding it.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_tables::{Scalar, Value};

use super::decls::int_ty;
use super::literal::{const_of, int_holding};
use super::literal_fix::Wording;
use super::report::{Expected, Repair, Shape};
use super::work::Fixed;
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn fit_literal(&mut self, lit: Lit, origin: Origin, want: &Want) -> Val {
        if let Want::Nothing = want {
            return Val::Lit { lit, origin };
        }
        // `~x` flips within an integer place's type (04 §6, bitwise); a
        // fold is its nearest 256th once a type meets it (04:82).
        let lit = match (lit, want) {
            (Lit::Not(x), Want::Exactly(Type::Scalar(s), _)) if s.integer() => {
                Lit::Int(crate::complement::flipped(!x, int_ty(*s)))
            }
            (Lit::Not(x), _) => Lit::Int(!x),
            (Lit::Exact(r), _) => Lit::Fixed(r.fixed()),
            (lit, _) => lit,
        };
        match want {
            Want::Exactly(t, site) => self.literal_into(lit, origin, t, site),
            Want::Bool(site) => self.literal_refused(lit, origin, Expected::Bool, site),
            Want::Integer(site) => match lit {
                Lit::Int(x) => match int_holding(x, false) {
                    Some(s) => const_of(x, s, origin),
                    None => self.int_out_of_range(x, None, origin, &site.range),
                },
                _ => self.literal_refused(lit, origin, Expected::Integer, site),
            },
            Want::Unsigned(site) => match lit {
                Lit::Int(x) if x < 0 => self.negative_count(origin, site),
                Lit::Int(x) => match int_holding(x, true) {
                    Some(s) => const_of(x, s, origin),
                    None if site.ticks => self.ticks_past_u32(origin, site),
                    None => self.int_out_of_range(x, Some(Scalar::U32), origin, &site.range),
                },
                _ => self.literal_refused(lit, origin, Expected::Unsigned, site),
            },
            Want::Nothing => Val::Lit { lit, origin },
        }
    }

    /// `lit` where a place of type `t` is expected.
    fn literal_into(&mut self, lit: Lit, origin: Origin, t: &Type, site: &Site) -> Val {
        match (lit, t) {
            (Lit::Int(x), Type::Scalar(s)) if s.integer() => {
                if fits(*s, x) {
                    const_of(x, *s, origin)
                } else {
                    self.int_out_of_range(x, Some(*s), origin, &site.range)
                }
            }
            (Lit::Int(x), Type::Scalar(s)) if s.fixed() => match x.checked_mul(256) {
                Some(raw) if fits(*s, raw) => fixed_const(raw, *s, origin),
                raw => self.fixed_out_of_range_at(*s, origin, site, raw),
            },
            (Lit::Fixed(f), Type::Scalar(s)) if s.fixed() => {
                if f.fits(*s) {
                    self.fixed_into(f, *s, origin, s.name())
                } else {
                    self.fixed_out_of_range_at(*s, origin, site, Some(f.raw))
                }
            }
            (Lit::Int(x), Type::Index(g, w)) => self.index_literal(x, (*g, *w), origin, t, site),
            (Lit::None, Type::Optional(_)) => Val::Typed(Typed {
                ty: t.clone(),
                origin,
                kind: TKind::None,
            }),
            _ => self.literal_refused(lit, origin, Expected::Type(t), site),
        }
    }

    /// D-TYPE-MISMATCH: `lit` where `want` is expected; a fixed-point
    /// literal into an integer names the integer it rounds to (question
    /// 213).
    fn literal_refused(
        &mut self,
        lit: Lit,
        origin: Origin,
        want: Expected<'_>,
        site: &Site,
    ) -> Val {
        let got = Val::Lit { lit, origin }.work();
        let into_integer = match want {
            Expected::Integer | Expected::Unsigned => Some(Scalar::U8),
            Expected::Type(Type::Scalar(s)) if s.integer() => Some(*s),
            _ => None,
        };
        let repair = match (lit, into_integer) {
            (Lit::Fixed(_), Some(t)) => Repair::Rounded(t),
            _ => self.repair(want, &got),
        };
        let why = self.mismatch(want, &got, origin, site, (repair, Shape::Tight));
        Val::unknown(origin, why)
    }

    /// A literal `x` where typed index `t` of `of` is expected: a constant
    /// below the array's length, the table's rows or the pool's capacity
    /// (03 ▸ Arrays, Tables; typed_index.rs).
    fn index_literal(
        &mut self,
        x: i64,
        (of, w): (ldh_ir::ast::IndexOf, ldh_ir::ast::IndexWidth),
        origin: Origin,
        t: &Type,
        site: &Site,
    ) -> Val {
        let Some(len) = self.decls.index_len(of) else {
            let why = self.defect(origin, "a typed index of no known length".to_owned());
            return Val::unknown(origin, why);
        };
        if (0..i64::from(len)).contains(&x) {
            return Val::Typed(Typed {
                ty: t.clone(),
                origin,
                kind: TKind::Const(Value::new(x, w.scalar())),
            });
        }
        let (value, ty) = (self.text(origin), self.decls.name(t));
        let d = if len == 0 {
            self.catalog_also(
                Code::LiteralRange,
                origin,
                &[("value", value), ("ty", &ty), ("place", &site.range)],
            )
        } else {
            let max = (len - 1).to_string();
            self.catalog(
                Code::LiteralRange,
                origin,
                &[
                    ("value", value),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", &site.range),
                ],
            )
        };
        let why = self.report(d.with_remedy(crate::typed_index::remedy(len)));
        Val::unknown(origin, why)
    }

    /// D-LITERAL-RANGE: integer literal `x` at `origin` that number type
    /// `ty` does not hold, or no integer type when None.
    pub(super) fn int_out_of_range(
        &mut self,
        x: i64,
        ty: Option<Scalar>,
        origin: Origin,
        place: &str,
    ) -> Val {
        // Reported at the literal as written, parentheses and all, as
        // today's checker reports at its CST node.
        let shown = self.parenthesized_origin(origin);
        let value = self.text(shown);
        let mut local = None;
        let d = match ty {
            Some(s) if s.fixed() => return self.fixed_out_of_range(s, origin, place),
            Some(s) => {
                let max = s.hi().to_string();
                let d = self.catalog(
                    Code::LiteralRange,
                    shown,
                    &[
                        ("value", value),
                        ("ty", s.name()),
                        ("max", &max),
                        ("place", place),
                    ],
                );
                local = self
                    .literal_written(x, s, origin)
                    .map(|slot| (slot, Wording::Range));
                d.with_remedy(crate::binary::int_range_remedy(x, int_ty(s), place))
            }
            None => self
                .catalog_also(
                    Code::LiteralRange,
                    shown,
                    &[
                        ("value", value),
                        ("ty", "any integer type"),
                        ("place", place),
                    ],
                )
                .with_remedy("write a value i32 or u32 holds"),
        };
        let why = self.report_local(d, local);
        Val::unknown(origin, why)
    }

    /// D-LITERAL-RANGE: the literal at `origin` past fixed-point type `s`
    /// at `site`. Beside a `px` operand or argument, the remedy names a
    /// value `px` holds, not the type it already is, as today's checker
    /// words it (arith_refusals.rs ▸ literal_beside_fixed; operands_beside.rs
    /// for a literal alone): a literal in an `if` beside one (review rv64a
    /// F3's fixer).
    /// `raw` is the literal's value in 256ths, where it has one.
    fn fixed_out_of_range_at(
        &mut self,
        s: Scalar,
        origin: Origin,
        site: &Site,
        raw: Option<i64>,
    ) -> Val {
        let d = self.fixed_range_diagnostic(s, origin, &site.range);
        let mut local = None;
        let d = if s == Scalar::Px && site.operand {
            d.with_remedy("use a value px holds")
        } else {
            local = raw
                .and_then(|raw| self.literal_written(raw, s, origin))
                .map(|slot| (slot, Wording::Range));
            d
        };
        let why = self.report_local(d, local);
        Val::unknown(origin, why)
    }

    /// D-LITERAL-RANGE: the literal at `origin` past fixed-point type `s`.
    pub(super) fn fixed_out_of_range(&mut self, s: Scalar, origin: Origin, place: &str) -> Val {
        let d = self.fixed_range_diagnostic(s, origin, place);
        let why = self.report(d);
        Val::unknown(origin, why)
    }

    /// [`Elab::fixed_out_of_range`]'s diagnostic: its remedy names the
    /// place and the bound the type holds, and `px` for an `fx` place
    /// (diagnostics audit ▸ Part 1).
    fn fixed_range_diagnostic(
        &self,
        s: Scalar,
        origin: Origin,
        place: &str,
    ) -> ldh_diag::Diagnostic {
        let (ty, max, min) = match s {
            Scalar::Fx => ("fx", "127.996", "-128"),
            _ => ("px", "32,767.996", "-32,768"),
        };
        let shown = self.parenthesized_origin(origin);
        let value = self.text(shown);
        // The whole range: a constant's text tells not its sign.
        let range = format!("from {min} to {max}");
        let remedy = match s {
            Scalar::Fx => format!("use px for {place}, or write a value {range}"),
            _ => format!("write a value {range}"),
        };
        self.catalog(
            Code::LiteralRange,
            shown,
            &[("value", value), ("ty", ty), ("max", max), ("place", place)],
        )
        .with_remedy(remedy)
    }

    /// A wait's count past `u32` (question 342), worded as wait_counts.rs
    /// words it.
    fn ticks_past_u32(&mut self, origin: Origin, site: &Site) -> Val {
        let value = self.text(origin);
        let d = self
            .catalog(
                Code::LiteralRange,
                origin,
                &[
                    ("value", value),
                    ("ty", "a count of ticks"),
                    ("max", "4294967295"),
                    ("place", &site.range),
                ],
            )
            .with_remedy("write a count from 1 to 4294967295");
        let why = self.report(d);
        Val::unknown(origin, why)
    }

    /// A negative literal where an unsigned integer is expected; at a
    /// wait, a count of ticks (wait_counts.rs).
    fn negative_count(&mut self, origin: Origin, site: &Site) -> Val {
        let value = self.text(origin);
        let (ty, remedy) = if site.ticks {
            ("a count of ticks", "write a count of 1 or more")
        } else {
            ("an unsigned integer", "write a value of 0 or more")
        };
        let d = self
            .catalog_also(
                Code::LiteralRange,
                origin,
                &[("value", value), ("ty", ty), ("place", &site.range)],
            )
            .with_remedy(remedy);
        let why = self.report(d);
        Val::unknown(origin, why)
    }

    /// Fixed-point literal `f`, which `s` holds, as a constant of `s`,
    /// warning W-INEXACT-LITERAL where rounding changed it.
    pub(super) fn fixed_into(&mut self, f: Fixed, s: Scalar, origin: Origin, ty: &str) -> Val {
        if !f.exact {
            self.inexact(f, s, origin, ty);
        }
        fixed_const(f.raw, s, origin)
    }

    fn inexact(&mut self, f: Fixed, s: Scalar, origin: Origin, ty: &str) {
        let lit = self.text(origin);
        let (value, neighbor) = (
            crate::write::decimal(f.raw),
            crate::write::decimal(f.neighbor),
        );
        let (num, nnum) = (f.raw.to_string(), f.neighbor.to_string());
        let d = if fits(s, f.neighbor) {
            self.catalog(
                Code::InexactLiteral,
                origin,
                &[
                    ("literal", lit),
                    ("ty", ty),
                    ("value", &value),
                    ("num", &num),
                    ("neighbor", &neighbor),
                    ("neighbor_num", &nnum),
                ],
            )
        } else {
            // At the type's end the other neighbor is outside it, and
            // written would be D-LITERAL-RANGE (review rv24 F6).
            let end = if f.neighbor > f.raw {
                "largest"
            } else {
                "smallest"
            };
            self.catalog_also(
                Code::InexactLiteral,
                origin,
                &[
                    ("literal", lit),
                    ("ty", ty),
                    ("value", &value),
                    ("num", &num),
                    ("end", end),
                ],
            )
            .with_remedy(format!(
                "write {value}, the value it stores (ldh fix writes it)"
            ))
        };
        let d = d
            .with_fix(self.span(origin.file.0, origin.span), lit, value.clone())
            .expect("W-INEXACT-LITERAL is fixable");
        self.report(d);
    }
}

fn fits(s: Scalar, raw: i64) -> bool {
    (s.lo()..=s.hi()).contains(&raw)
}

fn fixed_const(raw: i64, s: Scalar, origin: Origin) -> Val {
    Val::Typed(Typed {
        ty: Type::Scalar(s),
        origin,
        kind: TKind::Const(Value::new(raw, s)),
    })
}
