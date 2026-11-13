//! The built-in functions' values once their arguments are evaluated (04 ▸
//! 6), out of the frame that evaluates them (call.rs ▸ builtin). Every
//! argument arrives in the type the typed AST gave it, and the result is
//! of the call's type: `min`, `max` and `clamp` (now `min(max(…))`) hold
//! their arguments to one type, and `abs` of a literal is folded already
//! (part 12 ▸ The sugar table).

use ldh_ir::ast::{Builtin, Type};
use ldh_tables::{Value, ceil, floor, round};

use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::Exec;
use crate::forms::scalar;
use crate::value::{MISTYPED, Val};

impl<'a> Exec<'_, 'a> {
    /// A built-in's value from its arguments' values; `ty` is the call's.
    pub(crate) fn builtin_apply(
        &mut self,
        b: Builtin,
        vals: Vec<Val>,
        ty: &Type,
        at: &str,
    ) -> R<Val> {
        let result = || scalar(ty).ok_or_else(|| Fault::from(Unsupported::new(MISTYPED, at)));
        match (b, vals.as_slice()) {
            (Builtin::Abs, [Val::Num(v)]) => {
                // `abs` of a signed minimum overflows (04 ▸ 6).
                if v.ty().signed() && v.raw() == v.ty().lo() {
                    return Err(DebugCheck::AbsOverflow(*v).into());
                }
                Ok(Val::Num(Value::new(v.raw().abs(), v.ty())))
            }
            (Builtin::Min | Builtin::Max, [first, rest @ ..]) if !rest.is_empty() => {
                let f = if b == Builtin::Max {
                    ldh_tables::one_type::max
                } else {
                    ldh_tables::one_type::min
                };
                let t = result()?;
                let mut acc = first.num(t, at)?;
                for v in rest {
                    acc = f(acc, v.num(t, at)?).map_err(|e| Fault::arith(e, at))?;
                }
                Ok(Val::Num(acc))
            }
            (Builtin::Sign, [Val::Num(n)]) => Ok(Val::Num(Value::new(n.raw().signum(), result()?))),
            (Builtin::Floor, [Val::Num(v)]) => Ok(Val::Num(floor(*v))),
            (Builtin::Ceil, [Val::Num(v)]) => Ok(Val::Num(ceil(*v))),
            (Builtin::Round, [Val::Num(v)]) => Ok(Val::Num(round(*v))),
            (Builtin::Rand(stream), [lo, hi]) => {
                let (lo, hi) = (lo.int(at)?, hi.int(at)?);
                // `world.rng` is the default stream, then the program's
                // streams in id order (lib.rs ▸ Interp::new).
                let i = stream.map_or(0, |s| s.index() + 1);
                let s = self
                    .world
                    .rng
                    .get_mut(i)
                    .ok_or_else(|| Unsupported::new("an rng stream with no state", at))?;
                let r = i64::from(s.rand(lo as i16, hi as i16));
                Ok(Val::Num(Value::new(r, result()?)))
            }
            (Builtin::Len, [Val::Array(items)]) => {
                Ok(Val::Num(Value::new(items.len() as i64, result()?)))
            }
            _ => {
                Err(Unsupported::new("a built-in call the interpreter does not run yet", at).into())
            }
        }
    }
}
