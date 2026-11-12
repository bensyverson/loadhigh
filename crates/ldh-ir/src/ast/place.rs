//! Places: what an assignment writes and `&p` passes (design part 12 ▸
//! The typed AST), flat so a place of any length needs no recursion.

use super::expr::{Expr, Name};
use super::origin::Origin;
use super::ty::{FieldIx, Type};

/// A place: what an assignment writes and `&p` passes. It is flat, a base
/// and its segments in order, so a place of any length is built, printed
/// and dropped without recursion (review rv43 m5: one box per segment
/// overflowed the stack dropping a 60000-segment place).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The whole place's type, the last segment's (the base's, with none).
    pub ty: Type,
    pub origin: Origin,
    pub base: PlaceBase,
    pub segs: Vec<PlaceSeg>,
}

/// Where a place starts.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceBase {
    /// A local, parameter, owner field, global or `camera`.
    Name(Name),
    /// A field of the actor a reference names (`foe.hp`).
    ActorField { actor: Box<Expr>, field: FieldIx },
}

/// One step of a place, with the type of the place it steps into (the
/// base's, or the segment before's); its own type is the next segment's
/// `base_ty`, or the place's `ty` for the last.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceSeg {
    /// A field of a record or vector held in a place.
    Field { base_ty: Type, field: FieldIx },
    /// An element of an array or ring held in a place.
    Index { base_ty: Type, index: Box<Expr> },
}

impl Place {
    /// A place with no segments.
    pub fn base(ty: Type, origin: Origin, base: PlaceBase) -> Place {
        Place {
            ty,
            origin,
            base,
            segs: Vec::new(),
        }
    }

    /// This place, one segment further: the field `field` of type `ty`.
    pub fn field(mut self, field: FieldIx, ty: Type) -> Place {
        let base_ty = std::mem::replace(&mut self.ty, ty);
        self.segs.push(PlaceSeg::Field { base_ty, field });
        self
    }

    /// This place, one segment further: the element `index` of type `ty`.
    pub fn index(mut self, index: Expr, ty: Type) -> Place {
        let base_ty = std::mem::replace(&mut self.ty, ty);
        self.segs.push(PlaceSeg::Index {
            base_ty,
            index: Box::new(index),
        });
        self
    }
}
