//! `ring<T, N>` scene fields' `push` and `pop` (patterns.md Errata 37;
//! ldh-interp ring.rs): an item moves through the ring's buffer, a leaf
//! at a time, and the ops keep the header (the oldest item's index, the
//! count) and the items. `pop` is read by `let … else` in code whose
//! locals live in a frame (a `proc`, `fn` or task); any other reading of
//! it is refused by name.

use std::collections::HashMap;

use ldh_ir::ast::{self, Arg, Name, Origin, PlaceBase};
use ldh_ir::lir::{Cond, Op, Operand, Ring, ScriptOwner, Symbol, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{Leaf, leaves, size};
use crate::model::Model;

/// Each scene's rings' items, on a page apart from the union (the header
/// in the record resets the ring at the scene's start), and one buffer an
/// item moves through, placed from `*at`; by (scene, field index), each
/// header address still to fill.
pub(crate) fn place(
    m: &Model<'_>,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) -> Result<HashMap<(usize, usize), Ring>, LowerError> {
    let mut rings = HashMap::new();
    let mut buf_bytes = 0;
    for (si, &sc) in m.scenes.iter().enumerate() {
        let d = &m.p.scenes[sc.index()];
        for (fi, f) in d.fields.iter().enumerate() {
            let ast::Type::Ring(elem, n) = &f.ty else {
                continue;
            };
            let refuse = |what: &str| LowerError::Unsupported {
                what: what.to_owned(),
                at: m.at(&f.origin),
            };
            let lv = leaves(m.p, elem, m.refs).ok_or_else(|| {
                let why = crate::naming::unlaid(m.p, elem, m.refs);
                refuse(&format!("a ring whose item is {why}"))
            })?;
            let bytes = size(&lv);
            let total = u32::from(bytes) * n;
            if *n == 0 || *n > 128 || bytes == 0 || total > u32::from(page.size) {
                return Err(refuse("a ring of more than 128 items or past one page"));
            }
            let items = crate::statics::place(at, total as u16, page);
            words.push(Symbol {
                name: format!("wRing_{}_{}", d.name, f.name),
                address: items,
                bytes: total as u16,
            });
            buf_bytes = buf_bytes.max(bytes);
            rings.insert(
                (si, fi),
                Ring {
                    head: 0,
                    items,
                    capacity: *n as u8,
                    size: bytes as u8,
                    buf: 0,
                },
            );
        }
    }
    // A ring held in a `var`, or in a record wherever one is held (a
    // proc's local record included: review rv173 F3), moves its items
    // through the same buffer.
    for &g in &m.vars {
        buf_bytes = buf_bytes.max(item_bytes(m, &m.p.globals[g.index()].ty, 8));
    }
    let held =
        m.p.records
            .iter()
            .flat_map(|r| &r.fields)
            .map(|f| &f.ty)
            .chain(
                m.p.unions
                    .iter()
                    .flat_map(|u| &u.variants)
                    .flat_map(|v| v.fields.iter().map(|f| &f.ty)),
            );
    for t in held {
        buf_bytes = buf_bytes.max(item_bytes(m, t, 8));
    }
    if buf_bytes > 0 {
        let buf = crate::statics::place(at, buf_bytes, page);
        words.push(Symbol {
            name: "wRingBuf".to_owned(),
            address: buf,
            bytes: buf_bytes,
        });
        for r in rings.values_mut() {
            r.buf = buf;
        }
    }
    Ok(rings)
}

/// The largest item of a ring a value of type `t` holds, 0 for none.
fn item_bytes(m: &Model<'_>, t: &ast::Type, depth: u8) -> u16 {
    let Some(depth) = depth.checked_sub(1) else {
        return 0;
    };
    match t {
        ast::Type::Ring(elem, _) => leaves(m.p, elem, m.refs).map_or(0, |l| size(&l)),
        ast::Type::Array(elem, _) => item_bytes(m, elem, depth),
        ast::Type::Record(r) => m.p.records[r.index()]
            .fields
            .iter()
            .map(|f| item_bytes(m, &f.ty, depth))
            .max()
            .unwrap_or(0),
        _ => 0,
    }
}

/// A ring field's leaves in its scene's record: its oldest item's index,
/// then its count, which the trace leaves out.
pub(crate) fn header() -> Vec<Leaf> {
    ["head", "len"]
        .iter()
        .enumerate()
        .map(|(i, n)| Leaf {
            rel: i as u16,
            ty: Scalar::U8,
            path: format!(".{n}"),
            traced: false,
        })
        .collect()
}

impl Lower<'_> {
    /// The ring place `p` names: a scene's ring field, and its items' type.
    fn ring_of<'p>(&mut self, p: &'p ast::Place) -> Result<(Ring, &'p ast::Type), LowerError> {
        let o = &p.origin;
        let ast::Type::Ring(elem, n) = &p.ty else {
            return Err(LowerError::Internal("a ring call on no ring".into()));
        };
        if let Some(ring) = self.held_ring(p, elem, *n)? {
            return Ok((ring, elem));
        }
        let (scene, field) = match (&p.base, p.segs.is_empty()) {
            (PlaceBase::Name(Name::SceneField(s, f)), true) => (self.m.scene_ix(*s), *f),
            (PlaceBase::Name(Name::OwnerField(f)), true) if self.routine.is_none() => {
                match self.owner {
                    ScriptOwner::Scene(s) => (s, *f),
                    ScriptOwner::Kind(_) => {
                        return Err(self.unsupported("a ring field of an actor", o));
                    }
                }
            }
            _ => return Err(self.unsupported("a ring that is not a scene's field", o)),
        };
        let ring = self
            .statics
            .rings
            .get(&(scene, field.index()))
            .copied()
            .ok_or_else(|| self.unsupported("this ring", o))?;
        Ok((ring, elem))
    }

    /// A ring held in a `var` or in a record field below one (its leaves
    /// composite.rs's, header then items, at fixed addresses), else None
    /// for a scene's ring field; a ring at a computed place is refused.
    fn held_ring(
        &mut self,
        p: &ast::Place,
        elem: &ast::Type,
        n: u32,
    ) -> Result<Option<Ring>, LowerError> {
        if matches!(
            (&p.base, p.segs.is_empty()),
            (PlaceBase::Name(Name::SceneField(..)), true)
        ) || (matches!(&p.base, PlaceBase::Name(Name::OwnerField(_)))
            && p.segs.is_empty()
            && matches!(self.owner, ScriptOwner::Scene(_))
            && self.routine.is_none())
        {
            return Ok(None);
        }
        let o = &p.origin;
        let parts = self.place_parts(p)?;
        let held = || self.unsupported("a ring at a place not known at compile time", o);
        let Some(Operand::Abs { address: head, .. }) = parts.first().cloned() else {
            return Err(held());
        };
        let lv = leaves(self.m.p, &p.ty, self.m.refs).ok_or_else(held)?;
        let fixed = lv.len() == parts.len()
            && lv.iter().zip(&parts).all(
                |(l, o)| matches!(o, Operand::Abs { address, .. } if *address == head + l.rel),
            );
        if !fixed {
            return Err(held());
        }
        let item = leaves(self.m.p, elem, self.m.refs).map_or(0, |l| size(&l));
        // A ring the layout did not size the buffer for (a local of ring
        // type) is refused by name, not let overrun it.
        let buf = self
            .statics
            .words
            .iter()
            .find(|w| w.name == "wRingBuf" && w.bytes >= item)
            .map(|w| w.address)
            .ok_or_else(|| {
                self.unsupported(
                    "a ring held where the layout sizes no buffer for its items",
                    o,
                )
            })?;
        Ok(Some(Ring {
            head,
            items: head + 2,
            capacity: n as u8,
            size: item as u8,
            buf,
        }))
    }

    /// The ring's buffer as an item's leaves.
    fn ring_buf(
        &self,
        ring: &Ring,
        elem: &ast::Type,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let lv = leaves(self.m.p, elem, self.m.refs).ok_or_else(|| {
            let why = crate::naming::unlaid(self.m.p, elem, self.m.refs);
            self.unsupported(&format!("a ring whose item is {why}"), o)
        })?;
        Ok(lv
            .iter()
            .map(|l| Operand::Abs {
                address: ring.buf + l.rel,
                ty: l.ty,
            })
            .collect())
    }

    /// `r.push(v)`: `v` into the buffer, then the push.
    pub(crate) fn ring_push(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Inout(place), Arg::Value(v)] = c.args.as_slice() else {
            return Err(LowerError::Internal(
                "a ring push of other arguments".into(),
            ));
        };
        let (ring, elem) = self.ring_of(place)?;
        let buf = self.ring_buf(&ring, elem, o)?;
        self.copy_into(o, buf, v)?;
        self.op(o, Op::RingPush { ring });
        Ok(())
    }

    /// `let b = r.pop() else { … }`, `b` a frame local: the pop, then
    /// `otherwise` when the ring was empty, else the item into `b`.
    pub(crate) fn ring_pop_guard(
        &mut self,
        o: &Origin,
        binder: ast::LocalSlot,
        call: &ast::Call,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let [Arg::Inout(place)] = call.args.as_slice() else {
            return Err(LowerError::Internal("a ring pop of other arguments".into()));
        };
        if !self.framed() {
            return Err(self.unsupported(
                "a `let … else` of a ring's `pop` outside a proc, fn or task (its local in a frame)",
                o,
            ));
        }
        let (ring, elem) = self.ring_of(place)?;
        let buf = self.ring_buf(&ring, elem, o)?;
        let dst = self.frame_local(binder, o)?;
        let ok = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
        self.op(
            o,
            Op::RingPop {
                ring,
                ok: ok.clone(),
            },
        );
        let (got, empty) = (self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Truthy(ok),
                then: got,
                otherwise: empty,
            },
        );
        self.enter(empty);
        self.block(otherwise)?;
        if self.is_open() {
            return Err(LowerError::Internal(
                "a `let … else` whose `else` does not leave".into(),
            ));
        }
        self.enter(got);
        let held = crate::refs::is_ref(elem)
            .then(|| crate::refs::Held::of_leaves(&dst))
            .transpose()?;
        for (d, s) in dst.into_iter().zip(buf) {
            self.op(o, Op::Copy { dst: d, src: s });
        }
        // A reference item that reads `none` (a `none` pushed, or one whose
        // actor ended) leaves by the `else` too: the interpreter's `pop`
        // gives the item, and `let … else` tests it as any optional
        // (ldh-interp stmts.rs ▸ unwrap_into).
        if let Some(h) = held {
            let some = self.new_block(o);
            self.live_branch(h, o, some, empty)?;
            self.enter(some);
        }
        Ok(())
    }
}
