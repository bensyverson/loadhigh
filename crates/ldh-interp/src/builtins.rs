//! The built-in functions' values once their arguments are evaluated (04 ▸
//! 6), out of the frame that evaluates them (call.rs ▸ builtin).

use ldh_check::ty::Ty;
use ldh_tables::{Scalar, Value, ceil, floor, round};

use crate::arith::typed_pair;
use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::value::{Val, literal_operand, scalar_of, to_scalar};

impl<'a> Exec<'_, 'a> {
    /// A built-in's value from its arguments' values.
    pub(crate) fn builtin_apply(
        &mut self,
        name: &str,
        mut vals: Vec<Val<'a>>,
        ty: Option<&Ty>,
        stream: Option<usize>,
        at: &str,
    ) -> R<Val<'a>> {
        // A fixed-point literal argument is the call's type, or `fx` (04 ▸
        // 6, literals).
        if let [v @ Val::FixedLit(_)] = vals.as_mut_slice() {
            let t = ty
                .and_then(scalar_of)
                .filter(|t| t.fixed())
                .unwrap_or(Scalar::Fx);
            *v = Val::Num(to_scalar(v, t, at)?);
        }
        // `abs` of a literal-only local, which this interpreter keeps as its
        // literal, is computed in the local's type, the call's (03 ▸
        // Inference; review rv35 F2): `abs(k)` with `k` an `i8` -128 is the
        // AbsOverflow check. Only a signed type changes anything.
        if let ("abs", [v @ Val::IntLit(_)]) = (name, vals.as_mut_slice())
            && let Some(t) = ty.and_then(scalar_of).filter(|t| t.integer() && t.signed())
        {
            *v = Val::Num(literal_operand(v, t, at)?);
        }
        match (name, vals.as_slice()) {
            ("abs", [Val::IntLit(n)]) => n
                .checked_abs()
                .map(Val::IntLit)
                .ok_or_else(|| Fault::limit(Limit::LiteralOverflow, at)),
            ("abs", [Val::Num(v)]) => {
                // `abs` of a signed minimum overflows (04 ▸ 6).
                if v.ty().signed() && v.raw() == v.ty().lo() {
                    return Err(DebugCheck::AbsOverflow(*v).into());
                }
                Ok(Val::Num(Value::new(v.raw().abs(), v.ty())))
            }
            ("min" | "max", [_, rest @ ..]) if !rest.is_empty() => {
                let vals = in_typed_type(&vals, at)?;
                extremes(name == "max", &vals[0], &vals[1..], at)
            }
            ("clamp", [_, _, _]) => {
                let [v, lo, hi] = &in_typed_type(&vals, at)?[..] else {
                    unreachable!("three arguments stay three");
                };
                let low = extreme(true, v, lo, at)?;
                extreme(false, &low, hi, at)
            }
            ("sign", [v]) => {
                let raw = match v {
                    Val::Num(n) => n.raw(),
                    v => v.int(at)?,
                };
                Ok(Val::Num(Value::new(raw.signum(), Scalar::I8)))
            }
            ("floor", [Val::Num(v)]) => Ok(Val::Num(floor(*v))),
            ("ceil", [Val::Num(v)]) => Ok(Val::Num(ceil(*v))),
            ("round", [Val::Num(v)]) => Ok(Val::Num(round(*v))),
            ("rand", [lo, hi]) => {
                let (lo, hi) = (lo.int(at)?, hi.int(at)?);
                let s = &mut self.world.rng[stream.unwrap_or(0)];
                let r = i64::from(s.rand(lo as i16, hi as i16));
                // Typed as a literal is: the checker's type, or none for
                // two bare literals (04 ▸ 6, `rand`).
                Ok(match ty.and_then(scalar_of) {
                    Some(t) => Val::Num(Value::new(r, t)),
                    None => Val::IntLit(r),
                })
            }
            _ => {
                Err(Unsupported::new("a built-in call the interpreter does not run yet", at).into())
            }
        }
    }
}

/// The arguments of `max`, `min` or `clamp` with every literal in the
/// typed arguments' one type, wherever it stands (04 ▸ 6: the checker
/// holds each argument to that type; review rv61 F3: literals before the
/// typed argument folded among themselves first, so `max(200, 1.5, p)`
/// with a `px` `p` met 200 and 1.5 as `fx` and ran to 1.5). That type is
/// the typed arguments' fold, so `fx` with `px` is `px` wherever the `px`
/// stands (review rv63 F2: `max(f, 200.5, p)` held 200.5 to `fx`).
/// Unchanged where every argument is a literal.
fn in_typed_type<'a>(vals: &[Val<'a>], at: &str) -> R<Vec<Val<'a>>> {
    let Some(t) = vals
        .iter()
        .filter_map(|v| match v {
            Val::Num(n) => Some(n.ty()),
            _ => None,
        })
        .reduce(|a, b| ldh_tables::one_type::common(ldh_tables::BinOp::Add, a, b).unwrap_or(a))
    else {
        return Ok(vals.to_vec());
    };
    vals.iter()
        .map(|v| match v {
            Val::IntLit(_) | Val::FixedLit(_) => literal_operand(v, t, at).map(Val::Num),
            v => Ok(v.clone()),
        })
        .collect()
}

/// `max(a, b, …)` or `min(a, b, …)`: each argument met left to right with
/// the extreme so far, as the checker meets them (elab/min_max_n.rs), the
/// literals already in the typed arguments' type ([`in_typed_type`]); with
/// no typed argument the literals fold among themselves, as [`extreme`]
/// does two.
fn extremes<'a>(max: bool, first: &Val<'a>, rest: &[Val<'a>], at: &str) -> R<Val<'a>> {
    let mut acc = extreme(max, first, &rest[0], at)?;
    for v in &rest[1..] {
        acc = extreme(max, &acc, v, at)?;
    }
    Ok(acc)
}

/// `max(a, b)` or `min(a, b)` in their one type, a literal taking its
/// partner's (04 ▸ 6; rulings ▸ Fifty-second round 4 (6)).
fn extreme<'a>(max: bool, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    if let (Val::IntLit(x), Val::IntLit(y)) = (a, b) {
        return Ok(Val::IntLit(if max { *x.max(y) } else { *x.min(y) }));
    }
    let (x, y) = typed_pair(a, b, at)?;
    let f = if max {
        ldh_tables::one_type::max
    } else {
        ldh_tables::one_type::min
    };
    f(x, y).map(Val::Num).map_err(|e| Fault::arith(e, at))
}
