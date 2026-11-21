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

/// The slot `place` writes: its last field's, else its base's.
pub(super) fn place_slot(p: &ast::Program, place: &Place, ctx: Ctx) -> Option<Slot> {
    let last_field = place.segs.iter().rev().find_map(|s| match s {
        PlaceSeg::Field { base_ty, field } => Some((base_ty, *field)),
        PlaceSeg::Index { .. } => None,
    });
    if let Some((base_ty, field)) = last_field {
        return holder(p, base_ty).map(|h| Slot::Field(h, field));
    }
    match &place.base {
        PlaceBase::Name(n) => name_slot(n, ctx),
        PlaceBase::ActorField { actor, field } => {
            holder(p, &actor.ty).map(|h| Slot::Field(h, *field))
        }
    }
}
