//! `operands(op, e)`: the unary operators (part 12 ▸ Typing, judge 2;
//! 04 §6). `-` keeps a signed integer's or fixed point's type, negates a
//! `v2` or `vel2` componentwise, and an unsigned integer is
//! D-NEGATE-UNSIGNED; `~` keeps an integer's type, and on a
//! literal waits for its context (Lit::Not); `!` takes a `bool`. On a
//! literal `-` and `~` are exact.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type, UnaryOp};
use ldh_syntax::ast::{LitKind, UnOp};
use ldh_tables::Scalar;

use super::super::tree::{Expr, ExprKind};
use super::operands_pair::as_integer;
use super::{Elab, Lit, Reported, Site, Val, Want};
use crate::none_operand::{NONE_AS_INTEGER, NONE_AS_NUMBER};

impl<'a> Elab<'a, '_> {
    /// `op e`, `whole` the whole expression.
    #[inline(never)]
    pub(super) fn unary(&mut self, whole: Origin, op: UnOp, e: &Expr<'a>) -> Val {
        match op {
            UnOp::Not => {
                let v = self.check(e, &Want::Bool(Site::operand("!", "negated with !")));
                match v {
                    Val::Typed(e) => Val::Typed(unary_node(whole, UnaryOp::Not, Type::BOOL, e)),
                    v => self.unary_poisoned(whole, v),
                }
            }
            UnOp::Neg => {
                // A negated fixed-point literal is read with its sign, so
                // px's least value is one (04 Revision 97).
                if let ExprKind::Lit(LitKind::Fixed, text) = &e.kind {
                    let v = self.literal(LitKind::Fixed, &format!("-{}", text.trim()), whole);
                    self.record(e.origin, &v.work());
                    return v;
                }
                let v = self.synth(e);
                // `none`, plain or among an `if`'s literal values, is no
                // number (review rv64b F6; none_places.rs words it alike).
                let words = ("a number", "operand of -");
                if let Some(why) = self.refuse_nones(&v, words, NONE_AS_NUMBER) {
                    return Val::unknown(whole, why);
                }
                self.negate(whole, v)
            }
            UnOp::BitNot => {
                let v = self.synth(e);
                let words = ("an integer", "operand of ~");
                if let Some(why) = self.refuse_nones(&v, words, NONE_AS_INTEGER) {
                    return Val::unknown(whole, why);
                }
                self.complement(whole, v)
            }
        }
    }

    /// `-(x, y)` into a vector place: the literal takes the place's type,
    /// as `(x, y)` alone does, then negates (review rv58 F8).
    #[inline(never)]
    pub(super) fn negated_vector_literal(
        &mut self,
        whole: Origin,
        x: &Expr<'a>,
        want: &Want,
    ) -> Val {
        let operand = self.check(x, want);
        self.negate(whole, operand)
    }

    pub(super) fn negate(&mut self, whole: Origin, v: Val) -> Val {
        let lit = |lit| Val::Lit { lit, origin: whole };
        match v {
            Val::Lit { lit: l, .. } => match (l.int(), l.ratio()) {
                (Some(x), _) => match x.checked_neg() {
                    Some(n) => lit(Lit::Int(n)),
                    None => {
                        let why = self.literal_overflow(whole);
                        Val::unknown(whole, why)
                    }
                },
                (None, Some(r)) => match r.neg() {
                    Ok(n) => lit(Lit::Exact(n)),
                    Err(_) => {
                        let why = self.literal_overflow(whole);
                        Val::unknown(whole, why)
                    }
                },
                _ => {
                    let v = self.settle(Val::Lit {
                        lit: l,
                        origin: whole,
                    });
                    self.negate(whole, v)
                }
            },
            // A value set, or an `if` holding one: each value negated into
            // a value set (operands_set.rs), integers only.
            x if x.holds_set() => {
                if super::operands::literals(&x)
                    .iter()
                    .all(|l| l.int().is_some())
                {
                    self.negate_set(whole, x)
                } else {
                    let why =
                        self.defect(whole, "a fixed-point value beside a value set".to_owned());
                    Val::unknown(whole, why)
                }
            }
            // An `if` of literals is a literal (rulings ▸ Fifty-ninth round
            // 4): each value negated.
            Val::Pending(p) => {
                let mut leaf = |s: &mut Self, lit: Lit, _: Origin| {
                    s.negate(whole, Val::Lit { lit, origin: whole })
                };
                self.map_pending(*p, whole, &mut leaf)
            }
            Val::Typed(e) => {
                if let Some(why) = self.chain_unary(&e, "-", "an operand of -") {
                    return Val::unknown(whole, why);
                }
                let e = as_integer(e);
                match e.ty {
                    Type::Scalar(s) if s.integer() && !s.signed() => {
                        let why = self.negate_unsigned(whole, &e, s);
                        Val::unknown(whole, why)
                    }
                    // A vector negates componentwise (rulings ▸
                    // Sixty-seventh round 3): `vel = -vel` bounces.
                    Type::Scalar(_) | Type::V2 | Type::Vel2 if e.ty != Type::BOOL => {
                        let ty = e.ty.clone();
                        Val::Typed(unary_node(whole, UnaryOp::Neg, ty, e))
                    }
                    // A `Dir` negates as its unit `v2` (04 §6, the
                    // integrator's call on review rv58 F7).
                    Type::Dir => Val::Typed(unary_node(
                        whole,
                        UnaryOp::Neg,
                        Type::V2,
                        super::operands_pair::dir_unit(e),
                    )),
                    _ => {
                        let why = self.not_a_number(&e);
                        Val::unknown(whole, why)
                    }
                }
            }
            v => self.unary_poisoned(whole, v),
        }
    }

    fn complement(&mut self, whole: Origin, v: Val) -> Val {
        match v {
            Val::Lit { lit, origin } => match lit.int() {
                Some(x) => Val::Lit {
                    lit: Lit::Not(x),
                    origin: whole,
                },
                None => {
                    let v = self.settle(Val::Lit { lit, origin });
                    self.complement(whole, v)
                }
            },
            v @ (Val::Pending(_) | Val::Set(_)) => {
                let v = self.settle(v);
                self.complement(whole, v)
            }
            Val::Typed(e) => {
                if let Some(why) = self.chain_unary(&e, "~", "an operand of ~") {
                    return Val::unknown(whole, why);
                }
                let e = as_integer(e);
                match e.ty {
                    Type::Scalar(s) if s.integer() => {
                        let ty = e.ty.clone();
                        Val::Typed(unary_node(whole, UnaryOp::BitNot, ty, e))
                    }
                    _ => {
                        let why = self.not_an_integer("~", &e);
                        Val::unknown(whole, why)
                    }
                }
            }
            v => self.unary_poisoned(whole, v),
        }
    }

    /// D-OPTIONAL-RESULT where `e` is a chain's optional value.
    fn chain_unary(&mut self, e: &Typed, op: &str, misuse: &str) -> Option<Reported> {
        let inner = super::fit_typed::chained_value(&e.ty)?;
        Some(self.optional_result(e.origin, inner, &Site::operand(op, misuse)))
    }

    fn unary_poisoned(&mut self, whole: Origin, v: Val) -> Val {
        match v {
            Val::Unknown { why, .. } => Val::unknown(whole, why),
            v => {
                let why = self.defect(v.origin(), "an operand left untyped".to_owned());
                Val::unknown(whole, why)
            }
        }
    }

    /// D-NEGATE-UNSIGNED at `whole`, the negation of `e`, of unsigned type
    /// `s`, worded as binary.rs ▸ negate_unsigned words it.
    fn negate_unsigned(&mut self, whole: Origin, e: &Typed, s: Scalar) -> Reported {
        let wide = match s.bits() {
            8 => Some(Scalar::I16),
            16 => Some(Scalar::I32),
            _ => None,
        };
        // The fix replaces the operand as written, its parentheses with it:
        // `-(a + b)` to `-((a + b) as i16)`, not `-(a + b as i16)`.
        let written = self.parenthesized_origin(e.origin);
        let text = self.text(written);
        let shown = wide.unwrap_or(Scalar::I32).name();
        let d = self.catalog(
            Code::NegateUnsigned,
            whole,
            &[("operand", text), ("ty", s.name()), ("wide", shown)],
        );
        let d = match wide {
            Some(w) => d
                .with_fix(
                    self.span(written.file.0, written.span),
                    text,
                    format!("({text} as {w})"),
                )
                .expect("D-NEGATE-UNSIGNED is fixable"),
            None => d.with_remedy(format!(
                "a {} has no wider signed type: rethink the type",
                s.name()
            )),
        };
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `e`, negated and no number.
    fn not_a_number(&mut self, e: &Typed) -> Reported {
        let got = self.decls.name(&e.ty);
        let d = self
            .catalog(
                Code::TypeMismatch,
                e.origin,
                &[
                    ("want", "a number"),
                    ("place", "operand of -"),
                    ("got", &got),
                    ("expr", self.text(e.origin)),
                ],
            )
            .with_remedy(format!("- takes no {got}: negate a number"));
        self.report(d)
    }
}

/// Whether `x`, negated, is a vector literal whose place is a vector.
pub(super) fn vector_literal_into(x: &Expr<'_>, want: &Want) -> bool {
    matches!(x.kind, ExprKind::Tuple(_)) && matches!(want, Want::Exactly(Type::V2 | Type::Vel2, _))
}

fn unary_node(whole: Origin, op: UnaryOp, ty: Type, e: Typed) -> Typed {
    Typed {
        ty,
        origin: whole,
        kind: TKind::Unary {
            op,
            operand: Box::new(e),
        },
    }
}
