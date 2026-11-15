//! `match` statements (03 ▸ match): the scrutinee once, then the arms in
//! order, the first whose pattern matches and whose guard holds running
//! its body as a block of the trail, so an arm may wait.

use ldh_ir::ast::{Arm, Expr, Pattern, PatternKind};

use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::{Env, Frame, Key};
use crate::value::Val;

impl<'a> Exec<'_, 'a> {
    pub(crate) fn match_stmt(
        &mut self,
        scrutinee: &'a Expr,
        arms: &'a [Arm],
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let v = self.value(scrutinee, env, base)?;
        let start = env.slots.len();
        for arm in arms {
            let holds = self.pattern(&arm.pattern, &v, env, at)?
                && match &arm.guard {
                    Some(g) => self.value(g, env, base)?.truth(at)?,
                    None => true,
                };
            if holds {
                return Ok(Flow::Push(Frame::block(&arm.body, start)));
            }
            env.slots.truncate(start);
        }
        // The checker requires a `match` to be exhaustive; one no arm took
        // (a guard on every arm that fails) does nothing.
        Ok(Flow::Next)
    }

    /// Whether `v` matches `p`, binding `p`'s binders as it goes.
    pub(crate) fn pattern(&self, p: &'a Pattern, v: &Val, env: &mut Env, at: &str) -> R<bool> {
        Ok(match (&p.kind, v) {
            (PatternKind::Wild, _) => true,
            (PatternKind::Bind(b), _) => {
                env.push(Key::Local(b.slot), v.clone());
                true
            }
            (PatternKind::Const(c), Val::Num(n)) => c.raw() == n.raw(),
            (PatternKind::Member(m), Val::Num(n)) => i64::from(m.0) == n.raw(),
            // A row is its index (table.rs).
            (PatternKind::Row(_, r), Val::Num(n)) => i64::from(r.0) == n.raw(),
            (PatternKind::None, Val::Actor(r)) => self.world.present(*r)?.is_none(),
            // A chain's optional value that is none (chain.rs) matches no
            // constant, member or tuple; a `none =>` arm on an optional is
            // refused (rulings ▸ Sixty-first round 1).
            (
                PatternKind::Const(_)
                | PatternKind::Member(_)
                | PatternKind::Row(..)
                | PatternKind::Tuple(_),
                Val::Actor(None),
            ) => false,
            (PatternKind::Variant { variant, fields }, Val::Variant(v, payload)) => {
                if variant.0 != *v || fields.len() != payload.len() {
                    return Ok(false);
                }
                for (f, x) in fields.iter().zip(payload) {
                    if !self.pattern(f, x, env, at)? {
                        return Ok(false);
                    }
                }
                true
            }
            (PatternKind::Tuple(ps), Val::Vec2(x, y)) if ps.len() == 2 => {
                self.pattern(&ps[0], &Val::Num(*x), env, at)?
                    && self.pattern(&ps[1], &Val::Num(*y), env, at)?
            }
            _ => {
                return Err(Unsupported::new("this `match` pattern", at).into());
            }
        })
    }
}
