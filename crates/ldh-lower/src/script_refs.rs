//! An actor's fields through a reference a script holds (question 808
//! (a), rulings ▸ Hundred-ninth round 5; patterns.md Errata 222): an `if
//! let` binder or a `let` of a reference, in temporaries or kept across a
//! wait in its owner's storage (trail_frames.rs), neither at a fixed
//! address that `rarg` could read through. At each access the reference's
//! address is copied into `wRefAt` (refs.rs ▸ ref_ptr) and the field read
//! through it into temporaries at once, so no `Ind` through `wRefAt` stays
//! live while anything else can set it (two references in one statement,
//! a call, a cursor); a write evaluates its value first, then copies the
//! address, then stores. A reference's generation is not checked at a
//! field access, as a frame local's is not (calls.rs ▸ actor_local): the
//! checker refuses holding one across a wait where its actor can end.

use ldh_ir::ast::{self, ExprKind, Name, Origin, PlaceBase};
use ldh_ir::lir::{Op, Operand};

use crate::LowerError;
use crate::code::Lower;

/// Whether a script (an actor's or a scene's, or a handler) declares a
/// reference local, whose accesses go through `wRefAt`.
pub(crate) fn any(p: &ast::Program) -> bool {
    p.kinds
        .iter()
        .flat_map(|k| std::iter::once(&k.script).chain(k.handlers.iter().map(|h| &h.body)))
        .chain(
            p.scenes
                .iter()
                .flat_map(|s| std::iter::once(&s.script).chain(s.handlers.iter().map(|h| &h.body))),
        )
        .any(|b| b.locals.iter().any(|l| crate::refs::is_ref(&l.ty)))
}

impl Lower<'_> {
    /// The address leaf of the script-held reference local `slot`, if it
    /// is one the lowering holds (a temporary or a cell of its owner's).
    pub(crate) fn script_ref(&self, slot: u32) -> Option<Operand> {
        if self.framed() {
            return None;
        }
        match self.locals.get(&slot) {
            Some(o) => Some(o.clone()),
            None => self.local_parts.get(&slot)?.first().cloned(),
        }
    }

    /// The fixed address whose two bytes hold the script-held reference
    /// `slot`'s actor's address: its own cell's when that is one, else
    /// `wRefAt` once the address is copied there.
    pub(crate) fn script_ref_ptr(&mut self, slot: u32, o: &Origin) -> Result<u16, LowerError> {
        let addr = self
            .script_ref(slot)
            .ok_or_else(|| LowerError::Internal("a script reference with no cells".into()))?;
        self.ref_ptr(&addr, o)
    }

    /// Whether `e` names a script-held reference local.
    fn names_script_ref(&self, e: &ast::Expr) -> bool {
        matches!(&e.kind, ExprKind::Name(Name::Local(slot))
            if crate::refs::is_ref(&e.ty) && self.script_ref(slot.0).is_some())
    }

    /// `leaves`, read through a pointer some other access may set again,
    /// copied into temporaries at once.
    pub(crate) fn copied_out(
        &mut self,
        leaves: Vec<Operand>,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mut out = Vec::new();
        for src in leaves {
            if !matches!(src, Operand::Ind { ptr, .. } if self.scratch_ptr(ptr)) {
                out.push(src);
                continue;
            }
            let t = self.temp_of(src.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src,
                },
            );
            out.push(t);
        }
        Ok(out)
    }

    /// The leaves of `actor.field` as a place to write: through a
    /// script-held reference, `Ind` through the pointer [`Self::script_ref_ptr`]
    /// leaves, valid until the next access sets it; else
    /// [`Self::field_parts`]'s.
    pub(crate) fn actor_place_parts(
        &mut self,
        actor: &ast::Expr,
        field: ast::FieldIx,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        if self.names_script_ref(actor) {
            return self.actor_field_raw(actor, field);
        }
        self.field_parts(actor, field, o)
    }

    /// Whether `place` is written through a script-held reference.
    pub(crate) fn through_script_ref(&self, place: &ast::Place) -> bool {
        matches!(&place.base, PlaceBase::ActorField { actor, .. } if self.names_script_ref(actor))
    }

    /// `place = value` through a script-held reference: the value's
    /// leaves evaluated and kept first (it may read through another
    /// reference, which sets `wRefAt`), then the place's address copied,
    /// then the stores.
    pub(crate) fn assign_through_script_ref(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let mark = self.next_temp;
        let src = match crate::calls::user_call(value) {
            Some(c) => self.call_ret(o, c)?,
            None => self.parts(value)?,
        };
        let src = self.kept_leaves(src, o)?;
        let dst = self.place_parts(place)?;
        // A value whose leaves hold a wide text's run cannot fit a place
        // laid out narrower: refuse it rather than cut it (review rv226 F9,
        // rv230 F1).
        if src.len() > dst.len() {
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        if dst.len() != src.len() {
            return Err(LowerError::Internal(format!(
                "a copy of {} leaves into {}",
                src.len(),
                dst.len()
            )));
        }
        for (d, s) in dst.into_iter().zip(src) {
            self.op(o, Op::Copy { dst: d, src: s });
        }
        self.next_temp = mark;
        Ok(())
    }

    /// Each leaf not a constant or a temporary copied into one.
    pub(crate) fn kept_leaves(
        &mut self,
        src: Vec<Operand>,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mut out = Vec::new();
        for s in src {
            if matches!(s, Operand::Imm { .. } | Operand::Tmp { .. }) {
                out.push(s);
                continue;
            }
            let t = self.temp_of(s.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src: s,
                },
            );
            out.push(t);
        }
        Ok(out)
    }
}
