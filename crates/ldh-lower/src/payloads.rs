//! An event's payload (leaf 2pEmZm; patterns.md Errata 235): `emit E(a,
//! b)` and `on E(x, y)`. Each event with a payload has its words,
//! `wPay_<E>`, its values' leaves one after another; the emitter stores
//! its arguments there before K8's call, and each handler's entry copies
//! them into temporaries its binders name, or, for a binder read after a
//! wait, into its owner's storage (trail_frames.rs), so it never reads a
//! later emit's value. A busy handler is not entered, and no handler of
//! `E` is running when `E` is emitted before a wait (D-EVENT-CYCLE), so no
//! emit overwrites the words a handler has yet to copy.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::Operand;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{Leaf, leaves, size};
use crate::model::Model;

/// The words' name of event `name`'s payload.
fn word_name(name: &str) -> String {
    format!("wPay_{name}")
}

/// Each payload value's leaves, from the words' first byte.
fn payload_leaves(m: &Model<'_>, e: ast::EventId) -> Option<Vec<Vec<Leaf>>> {
    let mut at = 0;
    let mut out = Vec::new();
    for t in &m.p.events[e.index()].payload {
        let mut lv = leaves(m.p, t, m.refs)?;
        let n = size(&lv);
        for l in &mut lv {
            l.rel += at;
        }
        at += n;
        out.push(lv);
    }
    Some(out)
}

/// The payload words of every event that has a payload.
pub(crate) fn words(m: &Model<'_>) -> Result<Vec<(String, u16)>, LowerError> {
    let mut out = Vec::new();
    for &e in &m.events {
        let d = &m.p.events[e.index()];
        if d.payload.is_empty() {
            continue;
        }
        let lv = payload_leaves(m, e).ok_or_else(|| LowerError::Unsupported {
            what: format!(
                "an event's payload holding {}",
                d.payload
                    .iter()
                    .find(|t| leaves(m.p, t, m.refs).is_none())
                    .map_or_else(|| "this type".into(), crate::naming::shape)
            ),
            at: m.at(&d.origin),
        })?;
        // The last value's end: its leaves are numbered on from the others'.
        let bytes = lv
            .iter()
            .rev()
            .find_map(|v| v.last())
            .map_or(0, |l| l.rel + l.ty.bytes() as u16);
        if bytes > 0 {
            out.push((word_name(&d.name), bytes));
        }
    }
    Ok(out)
}

impl Lower<'_> {
    /// Payload value `i`'s leaves of event `e`, as places in its words.
    fn payload_places(&self, e: ast::EventId, o: &Origin) -> Result<Vec<Vec<Operand>>, LowerError> {
        let name = word_name(&self.m.p.events[e.index()].name);
        let base = self
            .statics
            .words
            .iter()
            .find(|w| w.name == name)
            .map(|w| w.address)
            .ok_or_else(|| LowerError::Internal(format!("{}: no {name}", self.m.at(o))))?;
        let lv = payload_leaves(self.m, e)
            .ok_or_else(|| LowerError::Internal(format!("{}: {name}'s leaves", self.m.at(o))))?;
        Ok(lv
            .iter()
            .map(|v| {
                v.iter()
                    .map(|l| Operand::Abs {
                        address: base + l.rel,
                        ty: l.ty,
                    })
                    .collect()
            })
            .collect())
    }

    /// `emit E(args)`'s stores: each argument into its payload words.
    pub(crate) fn store_payload(
        &mut self,
        o: &Origin,
        e: ast::EventId,
        args: &[ast::Expr],
    ) -> Result<(), LowerError> {
        let places = self.payload_places(e, o)?;
        let keep = self.next_temp;
        for (dst, a) in places.into_iter().zip(args) {
            self.copy_into(o, dst, a)?;
            self.next_temp = keep;
        }
        Ok(())
    }

    /// At an `on E(x, …)` handler's entry: each binder named by
    /// temporaries holding its payload value's leaves.
    pub(crate) fn bind_payload(
        &mut self,
        o: &Origin,
        e: ast::EventId,
        binders: &[ast::Binder],
    ) -> Result<(), LowerError> {
        let places = self.payload_places(e, o)?;
        let tys = self.m.p.events[e.index()].payload.clone();
        for ((b, src), ty) in binders.iter().zip(places).zip(&tys) {
            self.binder_origins.insert(b.slot.0, b.origin);
            // One a computed index reaches (held.rs).
            if let Some((cells, ty)) = self.trail_local_at(b.origin) {
                for (dst, src) in cells.clone().into_iter().zip(src) {
                    self.op(o, ldh_ir::lir::Op::Copy { dst, src });
                }
                self.bind_trail_local(b.slot.0, &ty, cells);
                continue;
            }
            let mut cells = Vec::new();
            for s in src {
                let t = self.temp_of(s.ty(), o)?;
                self.op(
                    o,
                    ldh_ir::lir::Op::Copy {
                        dst: t.clone(),
                        src: s,
                    },
                );
                cells.push(t);
            }
            let one =
                cells.len() == 1 && !crate::composite::is_composite(ty) && !self.checked_ref(ty);
            if one {
                self.locals.insert(b.slot.0, cells.remove(0));
            } else {
                self.local_parts.insert(b.slot.0, cells);
            }
        }
        Ok(())
    }
}

/// The payload binders of the handler at `origin`, an `on E(…)`.
pub(crate) fn handler_binders<'a>(
    p: &'a ast::Program,
    origin: &Origin,
) -> Option<(ast::EventId, &'a [ast::Binder])> {
    p.kinds
        .iter()
        .flat_map(|k| &k.handlers)
        .chain(p.scenes.iter().flat_map(|s| &s.handlers))
        .find(|h| h.origin == *origin)
        .and_then(|h| match &h.trigger {
            ast::Trigger::Event { event, binders } if !binders.is_empty() => {
                Some((*event, binders.as_slice()))
            }
            _ => None,
        })
}
