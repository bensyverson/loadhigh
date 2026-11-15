//! `ring<T, N>` methods (03 ▸ Types, Revisions 95 and 131): a
//! fixed-capacity stack. `push(v)` adds on top, `pop()` takes the top off
//! and gives it, `top()` gives it in place, `size()` counts, `clear()`
//! empties. `pop` and `top` give `T?`: none on an empty ring, as a chain's
//! none is (chain.rs), else the item itself, so `let … else`, `if let` and
//! `??` read it as they read any optional. The receiver is the call's
//! first argument, a place (`Callee::Ring`).

use ldh_ir::ast::{self, Arg, Callee, RingOp, Type};
use ldh_tables::Value;

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::place::PlaceRef;
use crate::trail::Env;
use crate::value::{ActorRef, MISTYPED, Val};

/// What a push on a full ring stops with: S4's G22 is not ruled
/// (question 600), and the interpreter runs no meaning the design has not
/// given.
pub const FULL_RING: &str = "a push on a full ring, whose meaning is open (S4's G22, question 600)";

/// What an index into a ring or a `for` over one stops with: which end
/// is item 0, and which item a walk visits first, is not stated (question
/// 601).
pub const RING_ORDER: &str =
    "an index into a ring or a `for` over one, whose order is open (question 601)";

impl<'a> Exec<'_, 'a> {
    /// Ring call `c` of result type `ty`, its receiver's actor `actor`
    /// when a chain has read it already (chain.rs ▸ chain_call), so the
    /// place's actor is not evaluated again.
    pub(crate) fn ring_call(
        &mut self,
        c: &'a ast::Call,
        ty: &Type,
        actor: Option<ActorRef>,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Val> {
        let (Callee::Ring(op), Some(Arg::Inout(place))) = (c.callee, c.args.first()) else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        let Type::Ring(_, capacity) = place.ty else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        let p = self.typed_place_with(place, actor, env, base)?;
        // The place, then the pushed value, then the ring as it is now.
        let pushed = match (op, c.args.get(1)) {
            (RingOp::Push, Some(Arg::Value(e))) => Some(self.value(e, env, base)?),
            (RingOp::Push, _) => return Err(Unsupported::new(MISTYPED, at).into()),
            _ => None,
        };
        let mut items = self.ring_items(&p, env, at)?;
        match op {
            RingOp::Push => {
                let v = pushed.expect("a push's value");
                if items.len() >= capacity as usize {
                    return Err(Unsupported::new(FULL_RING, at).into());
                }
                items.push(v);
                self.write(&p, Val::Ring(items), env, at)?;
                Ok(Val::Unit)
            }
            RingOp::Pop => {
                let top = items.pop();
                if top.is_some() {
                    self.write(&p, Val::Ring(items), env, at)?;
                }
                Ok(top.unwrap_or_else(|| crate::chain::none_of(ty)))
            }
            RingOp::Top => Ok(items.pop().unwrap_or_else(|| crate::chain::none_of(ty))),
            RingOp::Size => {
                // Through a chain the count is the chain's optional value.
                let count = match ty {
                    Type::Optional(inner) => inner,
                    _ => ty,
                };
                let s =
                    crate::forms::scalar(count).ok_or_else(|| Unsupported::new(MISTYPED, at))?;
                Ok(Val::Num(Value::new(items.len() as i64, s)))
            }
            RingOp::Clear => {
                if !items.is_empty() {
                    self.write(&p, Val::Ring(Vec::new()), env, at)?;
                }
                Ok(Val::Unit)
            }
        }
    }

    /// The items the ring at `p` holds now.
    fn ring_items(&mut self, p: &PlaceRef, env: &mut Env, at: &str) -> R<Vec<Val>> {
        match self.read(p, env, at)? {
            Val::Ring(items) => Ok(items),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }
}
