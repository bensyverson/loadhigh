//! `min` and `max` of three or more arguments (rulings ▸ Fifty-second
//! round 4 (6), one type for every argument): the typed arguments meet
//! left to right as `+`'s operands do; the first that does not meet the
//! first typed argument is D-MIXED-TYPES, naming that pair, its remedy
//! every argument cast to the one type holding them all
//! (operands_report.rs ▸ mixed_args). Where
//! they meet, every argument is checked against their one type, so a
//! literal adapts to it. Two arguments go through `operands`
//! (builtin_calls.rs ▸ min_max), except a `clamp`'s, whose three meet
//! first as these do, so its refusal names and casts the `clamp` written.

use ldh_ir::ast::{Builtin, Expr as Typed, Origin, Sugar, Type};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::{BinOp, Scalar, one_type};

use super::super::tree::{Expr, ExprKind};
use super::builtin_calls::{builtin_word, typed_call};
use super::call_args::written_value;
use super::operands_pair::as_integer;
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn min_max_n(&mut self, origin: Origin, b: Builtin, args: &[&Expr<'a>]) -> Val {
        let vals: Vec<Val> = args.iter().map(|a| self.synth(a)).collect();
        if vals.iter().any(|v| matches!(v, Val::Unknown { .. })) {
            // An argument that is no number is its own error beside poison
            // (review rv76 F4).
            let integers: Vec<Val> = vals.iter().cloned().map(integer_val).collect();
            let _ = self.no_number(origin, builtin_word(b), &integers);
            return self.poisoned_parts(origin, &vals);
        }
        if let Some(v) = fold_literals(origin, b, &vals) {
            return v;
        }
        let vals: Vec<Val> = vals.into_iter().map(integer_val).collect();
        let vals = self.fixed_beside_integer(vals);
        let word = builtin_word(b);
        if let Some(x) = vals.iter().find_map(|v| match v {
            Val::Typed(e) if super::fit_typed::chained_value(&e.ty).is_some() => Some(e.clone()),
            _ => None,
        }) {
            return self.chained_argument(origin, b, x);
        }
        let Some(one) = self.one_scalar(origin, word, &vals) else {
            return Val::unknown(origin, super::Reported::issued());
        };
        let one = match one {
            Ok(s) => Type::Scalar(s),
            Err(why) => return Val::unknown(origin, why),
        };
        let fitted = self.fit_arguments(origin, word, vals, &one, |_| true);
        if fitted.iter().all(|v| matches!(v, Val::Typed(_))) {
            let typed: Vec<Typed> = fitted
                .into_iter()
                .filter_map(|v| match v {
                    Val::Typed(e) => Some(e),
                    _ => None,
                })
                .collect();
            typed_call(origin, b, one, typed)
        } else {
            self.poisoned_parts(origin, &fitted)
        }
    }

    /// `vals` with each fixed-point literal settled to its own default
    /// where a typed integer argument stands among them, so it meets that
    /// integer as a typed `fx` does: D-MIXED-TYPES, as two arguments give
    /// (04:82; review rv55 F8).
    fn fixed_beside_integer(&mut self, vals: Vec<Val>) -> Vec<Val> {
        let integer = vals
            .iter()
            .any(|v| matches!(v, Val::Typed(e) if matches!(e.ty, Type::Scalar(s) if s.integer())));
        if !integer {
            return vals;
        }
        let fixed = |v: &Val| {
            super::operands::literals(v)
                .iter()
                .any(|l| matches!(l, Lit::Fixed(_) | Lit::Exact(_)))
        };
        vals.into_iter()
            .map(|v| if fixed(&v) { self.settle(v) } else { v })
            .collect()
    }

    /// `clamp(v, lo, hi)`, which the desugarer made `min(max(v, lo), hi)`
    /// (`origin` the `min`, `inner` the `max`, both with the clamp's sugar):
    /// its three typed arguments meet as `min` of three does, so where they
    /// are not one type D-MIXED-TYPES names the `clamp` written and its
    /// remedy casts every argument of it, not of the
    /// `min` or `max` it became. None for any other `min`.
    pub(super) fn clamp_whole(
        &mut self,
        origin: Origin,
        b: Builtin,
        inner: &Expr<'a>,
        hi: &Expr<'a>,
    ) -> Option<Val> {
        let clamp = Some(Sugar::Clamp);
        if b != Builtin::Min || origin.sugar != clamp || inner.origin.sugar != clamp {
            return None;
        }
        let ExprKind::Call(c) = &inner.kind else {
            return None;
        };
        let args: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
        let [v, lo] = args.as_slice() else {
            return None;
        };
        let v = self.synth(v);
        let lo = self.synth_beside(lo, &v);
        let partner = if matches!(v, Val::Typed(_)) { &v } else { &lo };
        let hi = self.synth_beside(hi, partner);
        let vals: Vec<Val> = [v, lo, hi]
            .into_iter()
            .map(|v| match v {
                Val::Typed(e) => Val::Typed(as_integer(e)),
                v => v,
            })
            .collect();
        // A fixed-point literal beside a typed integer meets it as an `fx`,
        // so D-MIXED-TYPES names and casts the `clamp` written, not the
        // `max` it became (review rv64a F3's fixer).
        let vals = self.fixed_beside_integer(vals);
        let Ok(vals) = <[Val; 3]>::try_from(vals) else {
            unreachable!("three arguments")
        };
        // An argument that is no number is refused as the `clamp` written,
        // as today's checker words it, not the `max` it became (leaf
        // vRdveu). A chain's optional value is min_max_of's to refuse
        // (D-OPTIONAL-RESULT), as for `min` and `max`.
        let chained = vals.iter().any(
            |v| matches!(v, Val::Typed(e) if super::fit_typed::chained_value(&e.ty).is_some()),
        );
        if !chained && let Some(why) = self.no_number(origin, "clamp", &vals) {
            return Some(Val::unknown(origin, why));
        }
        if let Some(why) = self.clamp_mixed(origin, &vals) {
            return Some(Val::unknown(origin, why));
        }
        let [v, lo, hi] = self.clamp_literals(origin, vals);
        let max = self.min_max_of(c.origin, Builtin::Max, v, lo);
        self.record(inner.origin, &max.work());
        Some(self.min_max_of(origin, Builtin::Min, max, hi))
    }

    /// `vals`, the arguments of call `word` at `origin`, each fitted to
    /// their one type `one` where `fits_here` lets it (04 ▸ 6: one type for
    /// every argument), worded for a literal argument (rulings ▸
    /// Fifty-fourth round 1): "an argument of
    /// max", as two arguments say it (operands.rs ▸ adapt), `px`'s remedy
    /// "use a value px holds" (an operand's site; fit_literal.rs), and only
    /// the first literal the type does not hold (review rv64a F3);
    /// every value after it is left Unknown, so the call is.
    fn fit_arguments(
        &mut self,
        origin: Origin,
        word: &str,
        vals: impl IntoIterator<Item = Val>,
        one: &Type,
        fits_here: impl Fn(&Val) -> bool,
    ) -> Vec<Val> {
        let site = Site {
            range: format!("an argument of {word}"),
            ..Site::operand(word, "added")
        };
        let want = Want::Exactly(one.clone(), site);
        let mut refused = None;
        let mut out = Vec::new();
        for v in vals {
            if let Some(why) = refused {
                out.push(Val::unknown(origin, why));
                continue;
            }
            if !fits_here(&v) {
                out.push(v);
                continue;
            }
            let waiting = v.waiting();
            let fitted = self.fit(v, &want);
            if waiting && let Val::Unknown { why, .. } = &fitted {
                refused = Some(*why);
            }
            out.push(fitted);
        }
        out
    }

    /// A clamp's arguments `vals`, which meet, with each literal fitted to
    /// their one type (04 ▸ 6: one type for every argument), worded as the
    /// `clamp` written. Met pairwise as `min(max(v, lo), hi)`, a literal
    /// `lo` would take `v`'s type alone: review rv63 F2's
    /// `clamp(f, 200.5, p)` held 200.5 to `fx` where `p` makes the clamp
    /// `px`, and `clamp(200, 1.5, p)` met 200 and 1.5 before `p`; and an
    /// integer literal was "an argument of max" (review rv64a F3). Under
    /// an integer one type only integer literals are fitted here; an `if`
    /// of literals is left to the pairs, and a fixed-point literal beside
    /// a typed integer was settled and refused before (clamp_mixed).
    #[inline(never)]
    fn clamp_literals(&mut self, origin: Origin, vals: [Val; 3]) -> [Val; 3] {
        let one = vals
            .iter()
            .filter_map(|v| match v {
                Val::Typed(e) => match e.ty {
                    Type::Scalar(s) => Some(s),
                    _ => None,
                },
                _ => None,
            })
            .reduce(|a, s| one_type::common(BinOp::Add, a, s).unwrap_or(a));
        let Some(one) = one.filter(|s| *s != Scalar::Bool) else {
            return vals;
        };
        let fits_here = |v: &Val| match v {
            _ if one.fixed() => v.waiting(),
            Val::Lit { lit, .. } => lit.int().is_some(),
            _ => false,
        };
        let fitted = self.fit_arguments(origin, "clamp", vals, &Type::Scalar(one), fits_here);
        let Ok(fitted) = <[Val; 3]>::try_from(fitted) else {
            unreachable!("three arguments")
        };
        fitted
    }

    /// D-MIXED-TYPES at clamp `origin` where two of its typed number
    /// arguments `vals` do not meet, met left to right.
    fn clamp_mixed(&mut self, origin: Origin, vals: &[Val]) -> Option<super::Reported> {
        let mut acc: Option<(&Typed, Scalar)> = None;
        for v in vals {
            let Val::Typed(e) = v else { continue };
            let Type::Scalar(s) = e.ty else { return None };
            if s == Scalar::Bool {
                return None;
            }
            acc = match acc {
                None => Some((e, s)),
                Some((first, a)) => match one_type::common(BinOp::Add, a, s) {
                    Ok(t) => Some((first, t)),
                    Err(_) => return Some(self.mixed_args(origin, "clamp", vals, (first, e))),
                },
            };
        }
        None
    }

    /// The typed arguments' one number type, met left to right; Err after
    /// the D-MIXED-TYPES of the first pair that does not meet. With no
    /// typed argument, the literals' default; None after a defect.
    fn one_scalar(
        &mut self,
        origin: Origin,
        word: &str,
        vals: &[Val],
    ) -> Option<Result<Scalar, super::Reported>> {
        if let Some(why) = self.no_number(origin, word, vals) {
            return Some(Err(why));
        }
        let mut acc: Option<(usize, Scalar)> = None;
        for (i, v) in vals.iter().enumerate() {
            let Val::Typed(e) = v else { continue };
            let Type::Scalar(s) = e.ty else {
                let what = format!("not yet elaborated: {word} of a {}", self.decls.name(&e.ty));
                self.defect(e.origin, what);
                return None;
            };
            acc = match acc {
                None => Some((i, s)),
                Some((first, a)) => match one_type::common(BinOp::Add, a, s) {
                    Ok(t) if a != Scalar::Bool && s != Scalar::Bool => Some((first, t)),
                    _ => {
                        let Val::Typed(l) = &vals[first] else {
                            return None;
                        };
                        let why = self.mixed_args(origin, word, vals, (l, e));
                        return Some(Err(why));
                    }
                },
            };
        }
        match acc {
            Some((_, s)) => Some(Ok(s)),
            None => {
                let lits: Vec<Lit> = vals.iter().flat_map(super::operands::literals).collect();
                super::if_expr::default_scalar(&lits).map(Ok)
            }
        }
    }

    /// D-TYPE-MISMATCH at the first argument of `vals` that is no number (a
    /// `bool`, a `text`), as two arguments' (operands_report.rs ▸ no_row),
    /// paired with the argument before it or, for the first, after it
    /// (review rv55 F2, F3). A vector keeps its defect: `max` of vectors
    /// is not yet elaborated past two.
    fn no_number(&mut self, origin: Origin, word: &str, vals: &[Val]) -> Option<super::Reported> {
        let refused = |v: &Val| match v {
            Val::Typed(e) => match e.ty {
                Type::Scalar(s) => s == Scalar::Bool,
                Type::V2 | Type::Vel2 => false,
                _ => true,
            },
            _ => false,
        };
        let w = vals.iter().position(refused)?;
        let partner = if w == 0 { 1 } else { w - 1 };
        let at = super::operands::At {
            whole: origin,
            op: SOp::Add,
            text: word.to_owned(),
            form: super::operands::Form::Call,
        };
        let (Val::Typed(wrong), other) = (&vals[w], self.settle(vals[partner].clone())) else {
            return None;
        };
        // Beside poison, judged alone (part 12 ▸ Unknown is poison; review
        // rv76 F4).
        let Val::Typed(other) = other else {
            return self.operand_alone(&at, wrong);
        };
        Some(if w == 0 {
            self.no_row(&at, wrong, &other)
        } else {
            self.no_row(&at, &other, wrong)
        })
    }
}

/// `v` read as its integer where it is a typed `Index` or `Row`.
fn integer_val(v: Val) -> Val {
    match v {
        Val::Typed(e) => Val::Typed(as_integer(e)),
        v => v,
    }
}

/// `min(1, 5, 3)`: integer literals alone fold exactly, as two do.
fn fold_literals(origin: Origin, b: Builtin, vals: &[Val]) -> Option<Val> {
    let ints: Option<Vec<i64>> = vals
        .iter()
        .map(|v| match v {
            Val::Lit { lit, .. } => lit.int(),
            _ => None,
        })
        .collect();
    let ints = ints?;
    let v = if b == Builtin::Min {
        ints.iter().min()
    } else {
        ints.iter().max()
    };
    Some(Val::Lit {
        lit: Lit::Int(*v?),
        origin,
    })
}
