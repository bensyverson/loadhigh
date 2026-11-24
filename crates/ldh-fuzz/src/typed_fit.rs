//! The exact answers property (2)'s walk asks of two types
//! ([`crate::typed_ast`]): whether a value fits a place with no conversion
//! node, and whether a cast or a widening converts between its types.

use ldh_ir::ast::{Cast, KindId, Program, ProtocolId, Type};
use ldh_tables::Scalar;

/// Whether a value of type `got` meets a place of type `want` with no
/// conversion: the same type, or a value ldh-ir has no conversion node
/// for because it is the same value in a wider type (a typed map handle as
/// any map, an actor as a protocol its kind conforms to, a pool as the
/// pool of such a protocol; every kind conforms to the root `Actor`, so a
/// reference or pool of any protocol is one of `Actor`).
pub(crate) fn fits(p: &Program, got: &Type, want: &Type) -> bool {
    use ldh_ir::ast::AssetKind;
    got == want
        || match (got, want) {
            (Type::Map(_), Type::Asset(AssetKind::Map)) => true,
            (Type::Kind(k), Type::Protocol(q)) | (Type::Pool(k), Type::ProtocolPool(q)) => {
                conforms(p, *k, *q)
            }
            (Type::Protocol(_), Type::Protocol(q))
            | (Type::ProtocolPool(_), Type::ProtocolPool(q)) => root(p, *q),
            (Type::Optional(a), Type::Optional(b)) => fits(p, a, b),
            _ => false,
        }
}

/// Whether kind `k` conforms to protocol `q`: `q` is the root `Actor`, or
/// one the kind declares.
fn conforms(p: &Program, k: KindId, q: ProtocolId) -> bool {
    root(p, q)
        || p.kinds
            .get(k.index())
            .is_some_and(|d| d.conforms.iter().any(|c| c.protocol == q))
}

/// Whether `q` is the root protocol `Actor`.
fn root(p: &Program, q: ProtocolId) -> bool {
    p.protocols
        .get(q.index())
        .is_some_and(|d| d.name == "Actor")
}

/// Whether `cast` converts `from` into `to`, as 04 §6 gives the pairs: a
/// number into a number, `bool` into an integer or fixed point, a tag (an enum's, `Dir`'s,
/// an index's, a row's or a frame's) into an integer, an integer or another
/// index or row into an index or a row, an integer into an enum, `Dir` or a
/// sprite's frame.
pub(crate) fn casts(cast: Cast, from: &Type, to: &Type) -> bool {
    let int = |t: &Type| matches!(t, Type::Scalar(s) if s.integer());
    let number = |t: &Type| matches!(t, Type::Scalar(s) if *s != Scalar::Bool);
    let tag = |t: &Type| matches!(t, Type::Index(..) | Type::Row(..));
    match cast {
        Cast::Number => number(from) && number(to),
        Cast::BoolInt => *from == Type::BOOL && int(to),
        Cast::BoolFixed => *from == Type::BOOL && matches!(to, Type::Scalar(s) if s.fixed()),
        Cast::TagInt => {
            (tag(from) || matches!(from, Type::Enum(_) | Type::Dir | Type::Frame(_))) && int(to)
        }
        Cast::IntIndex => (int(from) || tag(from)) && matches!(to, Type::Index(..)),
        Cast::IntRow => (int(from) || tag(from)) && matches!(to, Type::Row(..)),
        Cast::IntEnum => int(from) && matches!(to, Type::Enum(_) | Type::Dir),
        Cast::IntFrame => int(from) && matches!(to, Type::Frame(_)),
    }
}

/// Whether every value of `a` is one of `b`: an integer into a wider one,
/// or `fx` into `px`.
pub(crate) fn widens(a: Scalar, b: Scalar) -> bool {
    let ints = a.integer() && b.integer() && b.lo() <= a.lo() && a.hi() <= b.hi();
    ints || (a == Scalar::Fx && b == Scalar::Px)
}

/// Whether `t` is, or holds, the Error type: poison, judged no further.
pub(crate) fn poisoned(t: &Type) -> bool {
    match t {
        Type::Error => true,
        Type::Optional(t) | Type::Array(t, _) | Type::Ring(t, _) => poisoned(t),
        _ => false,
    }
}
