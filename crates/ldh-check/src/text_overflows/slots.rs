//! The places a text can be held ([`Slot`]), and which one a name, a
//! field read or a written place names where an expression stands
//! ([`Ctx`]).
//!
//! A slot holds the longest text anywhere in its value: an array's
//! elements, a union's payload. A field is one slot whichever value holds
//! it, so a record built anywhere, a field written through any path and a
//! table's column all give to it, and a field read through any path takes
//! from it; a text is read out of a record only through its field, so the
//! record's own slot need not see a field written in place.

use std::collections::HashSet;

use ldh_ir::ast::{
    self, CallableId, DefaultOf, EventId, FieldIx, GlobalId, KindId, LocalSlot, Owner, ParamIx,
    Place, PlaceBase, PlaceSeg, ProtocolId, RecordId, SceneId, Type,
};

/// A place a text can be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    /// A local of body `.0` (each body numbers its own).
    Local(u32, LocalSlot),
    Param(CallableId, ParamIx),
    /// What a callable returns.
    Result(CallableId),
    Global(GlobalId),
    Field(Holder, FieldIx),
    /// What a write through a protocol's field reaches: every conforming
    /// kind's field. A read through the protocol sees [`Slot::Field`],
    /// fed by each kind, but no kind's field may reach a sibling kind's
    /// through it (review rv218 F3).
    ProtocolWrite(ProtocolId, FieldIx),
    /// A default, standing for an argument or field left out.
    Default(DefaultOf),
    /// An event's payload value, what its handlers bind.
    Event(EventId, u32),
}

/// The declaration a field is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Holder {
    Record(RecordId),
    Kind(KindId),
    Scene(SceneId),
    Protocol(ProtocolId),
}

/// Where an expression stands, for what its names mean.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ctx {
    /// The body whose locals its `Local` names are.
    pub body: u32,
    pub callable: Option<CallableId>,
    pub owner: Option<Owner>,
    /// The item it is in, an index into flows.rs ▸ `Flows::items`; None in
    /// a std module, which is a library's and never warned of.
    pub item: Option<u32>,
}

/// Field `j` of `holder`.
pub(super) fn field_slot(holder: Holder, j: usize) -> Slot {
    Slot::Field(holder, FieldIx(j as u32))
}

/// The declaration whose field a value of type `ty` names (a reference's
/// kind, a record, a row's record); None for one with no fields to name.
pub(super) fn holder(p: &ast::Program, ty: &Type) -> Option<Holder> {
    match ty {
        Type::Optional(t) => holder(p, t),
        Type::Record(r) => Some(Holder::Record(*r)),
        Type::Kind(k) => Some(Holder::Kind(*k)),
        Type::Protocol(pr) => Some(Holder::Protocol(*pr)),
        Type::Row(t, _) => p.tables.get(t.index()).map(|t| Holder::Record(t.record)),
        _ => None,
    }
}

/// The slot a name holds where `ctx` stands.
pub(super) fn name_slot(n: &ast::Name, ctx: Ctx) -> Option<Slot> {
    Some(match *n {
        ast::Name::Local(l) => Slot::Local(ctx.body, l),
        ast::Name::Param(ix) => Slot::Param(ctx.callable?, ix),
        ast::Name::OwnerField(f) => Slot::Field(owner_holder(ctx.owner?), f),
        ast::Name::SceneField(s, f) => Slot::Field(Holder::Scene(s), f),
        ast::Name::Global(g) => Slot::Global(g),
        _ => return None,
    })
}

pub(super) fn owner_holder(o: Owner) -> Holder {
    match o {
        Owner::Kind(k) => Holder::Kind(k),
        Owner::Scene(s) => Holder::Scene(s),
    }
}

/// The slots `place` stands for, what reading it sees and what writing
/// it reaches: its last field's, else its base's. A protocol's field has
/// two (a write through the protocol reaches every conforming kind's
/// field, and a read sees them all, while no kind's field reaches a
/// sibling kind's through it); any other place is one slot both ways.
pub(super) fn place_slots(p: &ast::Program, place: &Place, ctx: Ctx) -> Option<(Slot, Slot)> {
    let last_field = place.segs.iter().rev().find_map(|s| match s {
        PlaceSeg::Field { base_ty, field } => Some((base_ty, *field)),
        PlaceSeg::Index { .. } => None,
    });
    if let Some((base_ty, field)) = last_field {
        return holder(p, base_ty).map(|h| field_slots(h, field));
    }
    let one = match &place.base {
        PlaceBase::Name(n) => {
            let slot = name_slot(n, ctx)?;
            (slot, slot)
        }
        PlaceBase::ActorField { actor, field } => {
            holder(p, &actor.ty).map(|h| field_slots(h, *field))?
        }
    };
    Some(one)
}

/// The slots field `field` of `h` stands for, read first and written.
fn field_slots(h: Holder, field: FieldIx) -> (Slot, Slot) {
    match h {
        Holder::Protocol(pr) => (Slot::Field(h, field), Slot::ProtocolWrite(pr, field)),
        _ => {
            let slot = Slot::Field(h, field);
            (slot, slot)
        }
    }
}

/// The slots a place of type `ty` with no initializer starts at (03
/// Revisions 203 and 204): a union's first variant's payload fields'
/// defaults, a payload field with no default at its own type's start,
/// and an array's or ring's elements at their type's. A record is
/// absent: its fields' defaults reach their per-type field slots, which
/// every field read goes through, so the record's own slot need not see
/// them. A type that holds itself (D-TYPE-HOLDS-ITSELF) ends where it
/// recurs, as start_reach's walk does; the worklist keeps a deep
/// nesting on the heap.
pub(super) fn start_slots(p: &ast::Program, ty: &Type) -> Vec<Slot> {
    let mut out: Vec<Slot> = Vec::new();
    let mut seen: HashSet<ast::UnionId> = HashSet::new();
    let mut todo: Vec<&Type> = vec![ty];
    while let Some(ty) = todo.pop() {
        let Type::Union(id) = ty else {
            if let Type::Array(t, _) | Type::Ring(t, _) = ty {
                todo.push(t);
            }
            continue;
        };
        if !seen.insert(*id) {
            continue;
        }
        let Some(first) = p.unions.get(id.index()).and_then(|u| u.variants.first()) else {
            continue;
        };
        for (j, field) in first.fields.iter().enumerate().rev() {
            let of = Slot::Default(DefaultOf::Payload(
                *id,
                ast::VariantIx(0),
                FieldIx(j as u32),
            ));
            if field.default.is_some() {
                out.push(of);
            } else {
                todo.push(&field.ty);
            }
        }
    }
    out
}
