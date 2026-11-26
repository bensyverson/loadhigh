//! The array rule `[for i in A..B: e]` as a value (03 ▸ Arrays, rulings ▸
//! Thirty-third round 1): B - A elements, `e` evaluated once for each value
//! of `i` from A, in order, with `i` bound as a local of its own type: the bounds', or the smallest
//! holding a literal range (`0..256` is a `u8`).
//! The checker makes the bounds constants and, outside a top-level `let`,
//! `e` a fill that does not use `i`; the evaluation is the same either way.

use ldh_ir::ast::{self, ExprKind, LocalSlot, Name, Type};
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::trail::{Env, Key};
use crate::value::{MISTYPED, Val};

impl<'a> Exec<'_, 'a> {
    /// `[for binder in from..to: element]`, of type `ty`; a frame of its
    /// own, so that `nesting_form`'s stays small (depth.rs).
    #[inline(never)]
    pub(crate) fn array_rule(
        &mut self,
        (binder, from, to, element): (LocalSlot, &'a ast::Expr, &'a ast::Expr, &'a ast::Expr),
        ty: &Type,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Val> {
        let (Val::Num(a), Val::Num(z)) = (self.value(from, env, base)?, self.value(to, env, base)?)
        else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        // The checker counts a length only where both bounds are literals
        // (03 ▸ Arrays); bounds that are other constants and disagree with
        // the type are its gap, not the program's fault.
        let Type::Array(_, n) = ty else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        if a.ty() != z.ty() || z.raw() - a.raw() != i64::from(*n) {
            return Err(
                Unsupported::new("an array rule whose bounds are not its length", at).into(),
            );
        }
        // The binder's own type, as its reads say: the smallest holding the
        // range, where the bounds are a wider pair (`0..256` is a `u8`).
        let at_type = binder_type(element, binder).unwrap_or(a.ty());
        let mark = env.slots.len();
        let mut out = Vec::with_capacity(*n as usize);
        for i in a.raw()..z.raw() {
            env.push(Key::Local(binder), Val::Num(Value::new(i, at_type)));
            let v = self.value(element, env, base);
            env.slots.truncate(mark);
            out.push(v?);
        }
        Ok(Val::Array(out))
    }
}

/// The scalar type the typed AST gives a read of `binder` in `e`, the
/// first it finds.
fn binder_type(e: &ast::Expr, binder: LocalSlot) -> Option<Scalar> {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if let (ExprKind::Name(Name::Local(s)), Type::Scalar(t)) = (&e.kind, &e.ty)
            && *s == binder
        {
            return Some(*t);
        }
        stack.extend(ldh_ir::reach::expr_children(e));
    }
    None
}
