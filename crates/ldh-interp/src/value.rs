//! Runtime values and the storage types places hold (04 ▸ 6 for the
//! numbers, which ldh-tables computes; 03 for the composite types).

use ldh_check::ty::{IntTy, Ty};
use ldh_tables::{Scalar, Value, convert, fixed_literal};

use crate::error::{Fault, R, Unsupported};

/// A live actor's identity: its walk group, its slot there and the slot's
/// generation when the reference was made (04 ▸ 3; 06 ▸ Trace).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActorRef {
    pub group: usize,
    pub slot: usize,
    /// Every reuse counted, unwrapped (memory.rs ▸ Group).
    pub generation: u32,
}

/// A value as evaluation produces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Val<'a> {
    Num(Value),
    /// An integer literal not yet given a type: it takes the type of the
    /// operand or place it meets (04 ▸ 6, last row of the first table).
    IntLit(i64),
    /// A fixed-point literal not yet given a type, as written: `fx` unless
    /// it meets a `px` (04 ▸ 6, literals).
    FixedLit(&'a str),
    /// A `v2` (components `px`) or `vel2` (components `fx`).
    Vec2(Value, Value),
    /// An actor reference; None is `none`.
    Actor(Option<ActorRef>),
    Array(Vec<Val<'a>>),
    /// An `inout` parameter: the caller's place it aliases.
    Ref(Box<crate::place::PlaceRef>),
    /// What a proc without a result gives.
    Unit,
}

/// The type a place stores, from the checker's type of the declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Storage {
    Scalar(Scalar),
    /// `v2` (`px` components) or `vel2` (`fx` components).
    Vec2(Scalar),
    Actor,
    Array(Box<Storage>, usize),
}

/// The scalar an integer type is.
pub fn int_scalar(i: IntTy) -> Scalar {
    match (i.signed, i.bits) {
        (false, 8) => Scalar::U8,
        (true, 8) => Scalar::I8,
        (false, 16) => Scalar::U16,
        (true, 16) => Scalar::I16,
        (false, _) => Scalar::U32,
        (true, _) => Scalar::I32,
    }
}

/// The scalar a checker type is stored as, when it is one: an enum is its
/// member index, a `u8` (03 ▸ Enums).
pub fn scalar_of(ty: &Ty) -> Option<Scalar> {
    Some(match ty.numeric() {
        Ty::Int(i) => int_scalar(*i),
        Ty::Bool => Scalar::Bool,
        Ty::Fx => Scalar::Fx,
        Ty::Px => Scalar::Px,
        Ty::Enum(_) => Scalar::U8,
        _ => return None,
    })
}

impl Storage {
    /// The storage of a declaration the checker typed `ty`; `at` names it
    /// for the error when the type is one this interpreter cannot store
    /// (records and the rest are not built yet; Unknown is a checker gap).
    pub fn of(ty: &Ty, at: &str) -> Result<Storage, Unsupported> {
        if let Some(s) = scalar_of(ty) {
            return Ok(Storage::Scalar(s));
        }
        Ok(match ty {
            Ty::V2 => Storage::Vec2(Scalar::Px),
            Ty::Vel2 => Storage::Vec2(Scalar::Fx),
            Ty::Kind(_) | Ty::Protocol(_) => Storage::Actor,
            Ty::Optional(inner) if matches!(**inner, Ty::Kind(_) | Ty::Protocol(_)) => {
                Storage::Actor
            }
            Ty::Array(elem, Some(n)) => {
                Storage::Array(Box::new(Storage::of(elem, at)?), *n as usize)
            }
            Ty::Unknown => {
                return Err(Unsupported::new(
                    "a declaration the checker left Unknown",
                    at,
                ));
            }
            _ => {
                return Err(Unsupported::new(
                    "a type the interpreter cannot store yet",
                    at,
                ));
            }
        })
    }

    /// The value a place of this storage holds before anything is written.
    pub fn zero<'a>(&self) -> Val<'a> {
        match self {
            Storage::Scalar(s) => Val::Num(Value::new(0, *s)),
            Storage::Vec2(s) => Val::Vec2(Value::new(0, *s), Value::new(0, *s)),
            Storage::Actor => Val::Actor(None),
            Storage::Array(elem, n) => Val::Array(vec![elem.zero(); *n]),
        }
    }
}

/// A literal or a typed value as a value of scalar `ty`. A typed value
/// converts as 04 ▸ 6's implicit conversions do (the checker has proved the
/// conversion exact); a literal takes the type (D-LITERAL-RANGE has proved
/// it fits). A store relies on the wrap: `z = ~0` with a `u8` `z` stores
/// the literal -1 as 255 (rv33).
pub fn to_scalar(v: &Val<'_>, ty: Scalar, at: &str) -> R<Value> {
    match v {
        Val::Num(n) => Ok(convert(*n, ty)),
        Val::IntLit(n) => Ok(Value::new(n << ty.frac(), ty)),
        Val::FixedLit(text) => fixed_literal(text, ty)
            .map(|l| Value::new(l.raw, ty))
            .map_err(|_| Unsupported::new("a fixed-point literal for an integer place", at).into()),
        _ => Err(Unsupported::new("a value where a number is needed", at).into()),
    }
}

/// What a literal its type cannot hold stops with: the checker refuses it,
/// so only a program run unchecked gets here, and wrapping the literal
/// would run a value no source wrote (review rv35 F1: `a8 += 300` added 44).
pub const LITERAL_RANGE: &str =
    "a literal its type cannot hold, which the checker refuses (D-LITERAL-RANGE)";

/// A literal operand as a value of its partner's scalar `ty` (04 ▸ 6, the
/// literal row), or a typed value as [`to_scalar`] converts it: unlike a
/// store, an operand the type cannot hold is never wrapped, but stops
/// ([`LITERAL_RANGE`]).
pub fn literal_operand(v: &Val<'_>, ty: Scalar, at: &str) -> R<Value> {
    if let Val::IntLit(n) = v {
        let raw = i128::from(*n) << ty.frac();
        if raw < i128::from(ty.lo()) || raw > i128::from(ty.hi()) {
            return Err(Unsupported::new(LITERAL_RANGE, at).into());
        }
    }
    to_scalar(v, ty, at)
}

/// `v` stored as the value `like` already holds is stored: the place keeps
/// its type, whatever the value's (the checker has proved it assignable).
pub fn store_like<'a>(v: Val<'a>, like: &Val<'a>, at: &str) -> R<Val<'a>> {
    Ok(match like {
        Val::Num(old) => Val::Num(to_scalar(&v, old.ty(), at)?),
        Val::Vec2(x, _) => {
            let (vx, vy) = components(&v, x.ty(), at)?;
            Val::Vec2(vx, vy)
        }
        Val::Array(old) => match v {
            Val::Array(items) if items.len() == old.len() => {
                let mut out = Vec::with_capacity(items.len());
                for (item, was) in items.into_iter().zip(old) {
                    out.push(store_like(item, was, at)?);
                }
                Val::Array(out)
            }
            _ => return Err(Unsupported::new("an array of another length", at).into()),
        },
        // An untyped local (a literal-only `var`) or an actor reference
        // takes the value as it is.
        _ => v,
    })
}

/// The value of storage `s`: what a declaration's initializer, a spawn's
/// argument or a call's by-value argument becomes.
pub fn store_as<'a>(v: Val<'a>, s: &Storage, at: &str) -> R<Val<'a>> {
    store_like(v, &s.zero(), at)
}

/// A `v2` or `vel2` value's components as `ty`.
pub fn components(v: &Val<'_>, ty: Scalar, at: &str) -> R<(Value, Value)> {
    match v {
        Val::Vec2(x, y) => Ok((convert(*x, ty), convert(*y, ty))),
        _ => Err(Unsupported::new("a value where a v2 is needed", at).into()),
    }
}

impl<'a> Val<'a> {
    /// The truth of a `bool` value.
    pub fn truth(&self, at: &str) -> R<bool> {
        match self {
            Val::Num(n) if n.ty() == Scalar::Bool => Ok(n.raw() != 0),
            _ => Err(Fault::from(Unsupported::new(
                "a value where a bool is needed",
                at,
            ))),
        }
    }

    /// The value as an integer: a typed integer's raw value or a literal's.
    pub fn int(&self, at: &str) -> R<i64> {
        match self {
            Val::Num(n) if n.ty().integer() => Ok(n.raw()),
            Val::IntLit(n) => Ok(*n),
            _ => Err(Unsupported::new("a value where an integer is needed", at).into()),
        }
    }
}
