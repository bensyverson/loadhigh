//! Method calls that are no ring's: a named stream's `bag.rand(a, b)` (04 ▸
//! 6, `rand` streams), typed as `rand(a, b)` is (builtin_calls.rs) and
//! drawing from the stream `bag`, so its call is `Builtin::Rand(Some(bag))`;
//! and a ring's method name called on a value of another type, which names
//! nothing (D-UNKNOWN-NAME, `u8.push is not declared`, as today's checker
//! words it: ring_method.rs ▸ method_on_scalar).

use ldh_ir::ast::{Builtin, Callee as IrCallee, ExprKind as TKind, RngId, Type};

use super::super::tree::{Call, Ident};
use super::{Elab, Reported, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `stream.rand(…)`, `stream` an `rng` declaration's name.
    #[inline(never)]
    pub(super) fn stream_rand(&mut self, c: &Call<'a>, stream: &str, want: &Want) -> Val {
        let Some(id) = self.decls.rngs.id(stream) else {
            return self.not_callable(c, "an rng with no id");
        };
        match self.builtin_call(c, "rand", want) {
            Val::Typed(mut e) => {
                if let TKind::Call(call) = &mut e.kind {
                    call.callee = IrCallee::Builtin(Builtin::Rand(Some(RngId(id))));
                }
                Val::Typed(e)
            }
            v => v,
        }
    }

    /// D-UNKNOWN-NAME at method `m`, a ring's method's name, called on a
    /// receiver of type `ty`, which is no ring and has no methods.
    #[inline(never)]
    pub(super) fn no_such_method(&mut self, ty: &Type, m: Ident<'a>) -> Reported {
        let name = format!("{}.{}", self.decls.name(ty), m.text);
        let at = self.token_origin(m.span);
        self.unknown_named(&name, &[], at)
    }
}
