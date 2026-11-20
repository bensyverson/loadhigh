//! The copy a walk over an array reads where something may write the
//! array while the walk runs (for_arrays.rs; 04 ▸ 3, `for` over an
//! array): a hidden `let` whose binder's origin is
//! [`ast::Hidden::Snapshot`]. In a `proc`, `fn` or task it is a frame
//! local like any other (frames.rs), which no second activation shares
//! (placed.rs). A script's or handler's locals are temporaries, which a
//! computed index cannot reach and a wait ends, so there each walk's copy
//! has a WRAM buffer of its own, `wSnap<n>`, which its walk alone uses: no
//! walk starts inside itself, since an `emit`'s handlers are other code
//! (D-EVENT-CYCLE refuses a handler's own event) and a spawn runs only
//! defaults (04 ▸ 3). Across a wait the buffer holds for an owner with
//! one instance, a scene or an unpooled kind; a pooled kind's slots share
//! their code, so a copy held across a wait there is refused by name.

use std::collections::HashMap;

use ldh_ir::ast::{self, ExprKind, Name, Origin, StmtKind};
use ldh_ir::lir::{ArrayAt, Operand, ScriptOwner, Symbol};

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{leaves, size};
use crate::model::Model;
use crate::statics::{Slot, place as place_at, visit};

/// A buffer for every walk's copy in a trail's code (not a callable's,
/// whose frame holds it), by its binder's origin, placed from `*at`. A
/// copy of a type with no leaves gets none (refused where it is lowered).
pub(crate) fn place(
    m: &Model<'_>,
    at: &mut u16,
    page: u16,
    half: u16,
    words: &mut Vec<Symbol>,
) -> HashMap<Origin, Slot> {
    let mut out = HashMap::new();
    for t in m.kind_trails.iter().chain(&m.scene_trails).flatten() {
        visit(t.block, &mut |s| {
            let StmtKind::Let { binder, value } = &s.kind else {
                return;
            };
            if !crate::for_arrays::is_snapshot(binder) || out.contains_key(&binder.origin) {
                return;
            }
            let Some(lv) = leaves(m.p, &value.ty, m.refs) else {
                return;
            };
            let bytes = size(&lv).max(1);
            // The emitter keeps a section on one side of WRAM's second 4 KB
            // (ldh-gb's WRAMX), which only a buffer wider than a page can
            // straddle.
            if bytes > page {
                let start = u32::from(*at).div_ceil(u32::from(page)) * u32::from(page);
                if start < u32::from(half) && start + u32::from(bytes) > u32::from(half) {
                    *at = half;
                }
            }
            let address = place_at(at, bytes, page);
            words.push(Symbol {
                name: format!("wSnap{}", out.len()),
                address,
                bytes,
            });
            out.insert(
                binder.origin,
                Slot {
                    offset: address,
                    leaves: lv,
                },
            );
        });
    }
    out
}

impl Lower<'_> {
    /// `let s = value`, a walk's copy in a trail's code: into its buffer,
    /// which the local then names, across a wait too.
    pub(crate) fn let_snapshot(
        &mut self,
        o: &Origin,
        binder: &ast::Binder,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        if let ScriptOwner::Kind(k) = self.owner
            && self.statics.pooled[k]
            && self.m.waiting_snapshots.contains(&binder.origin)
        {
            return Err(self.unsupported(
                "a `for` over an array that needs a copy, whose body waits, in a pooled kind's code (a copy per slot is not built)",
                o,
            ));
        }
        let slot = self.statics.snapshots.get(&binder.origin).ok_or_else(|| {
            let what = format!(
                "a `for` over {} (a copy of it)",
                crate::naming::shape(&value.ty)
            );
            self.unsupported(&what, o)
        })?;
        let dst = crate::calls::abs_leaves(slot);
        self.copy_into(o, dst.clone(), value)?;
        self.local_parts.insert(binder.slot.0, dst);
        self.stored.insert(binder.slot.0);
        Ok(())
    }

    /// Where a computed index into `base` reads when it names a walk's
    /// copy in a trail's buffer.
    pub(crate) fn snapshot_at(&self, base: &ast::Expr) -> Option<ArrayAt> {
        let ExprKind::Name(Name::Local(slot)) = &base.kind else {
            return None;
        };
        let Some(Operand::Abs { address, .. }) = self.local_parts.get(&slot.0)?.first() else {
            return None;
        };
        self.statics
            .snapshots
            .values()
            .any(|s| s.offset == *address)
            .then_some(ArrayAt::Ram(*address))
    }
}
