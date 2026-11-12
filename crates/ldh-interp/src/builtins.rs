//! The built-in functions' values once their arguments are evaluated (04 ▸
//! 6), out of the frame that evaluates them (call.rs ▸ builtin).

use ldh_check::ty::Ty;
use ldh_tables::{Scalar, Value, ceil, floor, round};

use crate::arith::typed_pair;
use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::Exec;
use crate::value::{Val, scalar_of, to_scalar};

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
        // A shifted literal argument as the literal it is with no type
        // (contextual.rs ▸ exact), as before the type was kept.
        for v in vals.iter_mut() {
            *v = std::mem::replace(v, Val::Unit).settled(at)?;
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
            ("min" | "max", [a, b]) => extreme(name == "max", a, b, at),
            ("clamp", [v, lo, hi]) => {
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

/// `max(a, b)` or `min(a, b)` in their common type (04 ▸ 6).
fn extreme<'a>(max: bool, a: &Val<'a>, b: &Val<'a>, at: &str) -> R<Val<'a>> {
    if let (Val::IntLit(x), Val::IntLit(y)) = (a, b) {
        return Ok(Val::IntLit(if max { *x.max(y) } else { *x.min(y) }));
    }
    let (x, y) = typed_pair(a, b, at)?;
    let f = if max {
        ldh_tables::max
    } else {
        ldh_tables::min
    };
    f(x, y).map(Val::Num).map_err(|e| Fault::arith(e, at))
}
