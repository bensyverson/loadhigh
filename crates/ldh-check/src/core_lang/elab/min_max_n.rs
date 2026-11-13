//! `min` and `max` of three or more arguments (rulings ▸ Fifty-second
//! round 4 (6), one type for every argument): the typed arguments meet
//! left to right as `+`'s operands do; the first that does not meet the
//! first typed argument is D-MIXED-TYPES, naming that pair, its remedy
//! every argument cast to the one type holding them all
//! (operands_report.rs ▸ mixed_args, as one_type_args.rs words it). Where
//! they meet, every argument is checked against their one type, so a
//! literal adapts to it. Two arguments go through `operands`
//! (builtin_calls.rs ▸ min_max).

use ldh_ir::ast::{Builtin, Expr as Typed, Origin, Type};
use ldh_tables::{BinOp, Scalar, one_type};

use super::super::tree::Expr;
use super::builtin_calls::{builtin_word, typed_call};
use super::operands_pair::as_integer;
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn min_max_n(&mut self, origin: Origin, b: Builtin, args: &[&Expr<'a>]) -> Val {
        let vals: Vec<Val> = args.iter().map(|a| self.synth(a)).collect();
        if vals.iter().any(|v| matches!(v, Val::Unknown { .. })) {
            return self.poisoned_parts(origin, &vals);
        }
        if let Some(v) = fold_literals(origin, b, &vals) {
            return v;
        }
        let vals: Vec<Val> = vals
            .into_iter()
            .map(|v| match v {
                Val::Typed(e) => Val::Typed(as_integer(e)),
                v => v,
            })
            .collect();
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
        let site = Site::argument("x", word);
        let fitted: Vec<Val> = vals
            .into_iter()
            .map(|v| self.fit(v, &Want::Exactly(one.clone(), site.clone())))
            .collect();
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

    /// The typed arguments' one number type, met left to right; Err after
    /// the D-MIXED-TYPES of the first pair that does not meet. With no
    /// typed argument, the literals' default; None after a defect.
    fn one_scalar(
        &mut self,
        origin: Origin,
        word: &str,
        vals: &[Val],
    ) -> Option<Result<Scalar, super::Reported>> {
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
