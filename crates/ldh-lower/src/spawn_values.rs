//! A spawn as a value (leaf 2pEmZm; patterns.md Errata 233): `let b =
//! spawn K(…) in pool`, a spawn assigned to a reference place or passed
//! on. The interpreter's value is the actor made, or `none` when the pool
//! was full (ldh-interp lifecycle.rs ▸ spawn); K3's spawn routine leaves
//! `HL` the reserved slot's address, or 0, so the value is that address
//! in a `u16` temporary: a reference as a value (refs.rs), which a store
//! into the checked form stamps with the slot's generation as any live
//! reference's is.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `dst` = the actor `spawn` makes, as its slot's address, or 0.
    pub(crate) fn spawn_value(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        dst: Operand,
    ) -> Result<(), LowerError> {
        if dst.ty() != Scalar::U16 {
            return Err(LowerError::Internal(format!(
                "{}: a spawn's reference into a {:?}",
                self.m.at(o),
                dst.ty()
            )));
        }
        if let Operand::Tmp { .. } = dst {
            return self.spawn_at(o, spawn, None, Some(dst));
        }
        let at = self.temp_of(Scalar::U16, o)?;
        self.spawn_at(o, spawn, None, Some(at.clone()))?;
        self.op(o, Op::Copy { dst, src: at });
        Ok(())
    }

    /// `guard let b = r else { … }` (`let b = r else …`), `r` an optional
    /// reference other than a spawn: `if let`'s binding and test
    /// (code_flow.rs), `otherwise` run where it reads `none`; `b` stays
    /// bound after it.
    pub(crate) fn guard_ref(
        &mut self,
        o: &Origin,
        pattern: &ast::Pattern,
        value: &ast::Expr,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let (bound, none) = (self.new_block(o), self.new_block(o));
        let start = self.next_temp;
        self.if_let(o, pattern, value, bound, none)?;
        // Past the guard only the binder is held: what computed the value
        // and the `else`'s own locals are free again.
        let held = self.binder_end(pattern).max(start);
        let before = self.turn;
        self.enter(none);
        self.block(otherwise)?;
        if self.reached() {
            self.finish(o, Term::Goto(bound));
        }
        self.next_temp = held;
        self.turn = before;
        self.enter(bound);
        Ok(())
    }

    /// Past the last temporary `pattern`'s binder is held in; 0 where it
    /// is in none (a frame's or its owner's bytes).
    fn binder_end(&self, pattern: &ast::Pattern) -> u8 {
        let ast::PatternKind::Bind(b) = &pattern.kind else {
            return 0;
        };
        let one = self.locals.get(&b.slot.0).into_iter();
        let many = self.local_parts.get(&b.slot.0).into_iter().flatten();
        one.chain(many)
            .filter_map(|cell| match *cell {
                Operand::Tmp { index, ty } => Some(index + ty.bytes() as u8),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    /// `guard let b = r else { … }` whose test can never hold: `r` is a
    /// protocol reference no kind conforms to, or the pattern binds one (03
    /// ▸ Protocols, Revision 1366). `r` is evaluated, the `else` runs, and,
    /// since it leaves, what follows the guard is unreachable: the rest of
    /// the block is not lowered.
    pub(crate) fn guard_never(
        &mut self,
        pattern: &ast::Pattern,
        value: &ast::Expr,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let o = &value.origin;
        let (bound, none) = (self.new_block(o), self.new_block(o));
        self.if_let(o, pattern, value, bound, none)?;
        let before = self.turn;
        self.enter(none);
        self.block(otherwise)?;
        if self.reached() {
            return Err(LowerError::Internal(
                "a `guard let`'s `else` that falls through".into(),
            ));
        }
        self.turn = before;
        self.enter(bound);
        self.dead_after = true;
        Ok(())
    }
}
