//! D-TYPE-MISMATCH (rulings ▸ Twenty-fourth round 3; 08): a value of one
//! kind of type where another is expected, in an assignment or an argument.
//! Numbers among themselves are D-NARROWING's and D-MIXED-WIDTH's, and an
//! optional where a reference is wanted is D-OPTIONAL-UNCHECKED's (the flow
//! walk's for a name, optional_escapes.rs ▸ optional_reference_escapes for a
//! pool subscript or a chain), so neither is a mismatch here; an Unknown
//! side never is (03 ▸ Inference, rule 4). The
//! fix is attached only where `as` keeps every value (08 ▸ Style guide 5).

use ldh_syntax::ast::Expr;

use crate::check::Checker;
use crate::ty::{IntTy, Ty};

/// How a mismatch may be repaired.
pub(crate) enum Repair {
    /// `e as T` keeps every value: a `bool` to an integer.
    ExactAs,
    /// Only the author can say: the remedy alone.
    Remedy,
    /// Two arrays of different lengths, which `as` cannot convert.
    Length,
    /// A fixed-point value where integer type `t` is expected (rulings ▸
    /// Forty-seventh round 12, question 213): `as` floors (04 §6), so the
    /// remedy names rounding and flooring and the suggestion rounds; a
    /// fixed-point literal's remedy is to write an integer.
    Rounded,
    /// A `v2` where a `vel2` is expected: each component converts, `as fx`
    /// (interpreter-checked), since no `as` converts a vector.
    Components,
}

impl<'a> Checker<'a, '_> {
    /// Whether a value of type `got` cannot stand where `want` is expected,
    /// and how to repair it; None when it can, or when either is not known.
    pub fn mismatch(&self, want: &Ty, got: &Ty) -> Option<Repair> {
        use Ty::*;
        let numeric = |t: &Ty| matches!(t, Int(_) | IntLit(_) | FixedLit | Fx | Px);
        match (want, got) {
            (Unknown, _) | (_, Unknown) | (Unit, _) | (_, Unit) => None,
            (Optional(w), Optional(g)) => self.mismatch(w, g),
            (Optional(w), g) => self.mismatch(w, g),
            // An optional reference of another kind than the one expected
            // is that mismatch; of the same kind it is D-OPTIONAL-UNCHECKED
            // (optional_escapes.rs ▸ optional_reference_escapes; rulings ▸
            // Seventy-eighth round 2), as the elaborator reads it.
            (Kind(_) | Protocol(_), Optional(g)) if g.is_actor_ref() => self.mismatch(want, g),
            (_, Optional(_)) => None,
            // A typed index is made by a literal in range, a binder or a
            // cast, never by another index or
            // a plain number (03 ▸ Arrays); elsewhere it is a `u8`.
            (Index(a, _), Index(b, _)) => (a != b).then_some(Repair::Remedy),
            (Index(..), IntLit(_)) => None,
            (Index(..), _) => Some(Repair::Remedy),
            (w, Index(..)) => self.mismatch(w, got.numeric()),
            // A row likewise, made by a row name, a pair binder or a cast,
            // and never by a literal (rulings ▸ Forty-eighth round 21).
            (Row(a, _), Row(b, _)) => (a != b).then_some(Repair::Remedy),
            (Row(..), _) => Some(Repair::Remedy),
            // Where its record is expected a row stands for the row it
            // names, copied (03 ▸ Records: a ROM record copies into RAM).
            (Record(r), Row(t, _))
                if self.syms.tables.get(t.as_str()).is_some_and(|s| s.row == r) =>
            {
                None
            }
            (w, Row(..)) => self.mismatch(w, got.numeric()),
            (Tile(a), Tile(b)) => (a != b).then_some(Repair::Remedy),
            // A map handle of one tileset stands where any map is expected;
            // nothing proves a bare `map` holds the tileset a `T.Map` needs
            // (rulings ▸ Sixty-seventh round 9).
            (Map(a), Map(b)) => (a != b).then_some(Repair::Remedy),
            (Asset(crate::ty::AssetKind::Map), Map(_)) => None,
            // unit4 (leaf hMtGeg) integration arm: a frame or an animation
            // of another sprite (03 ▸ Asset handles).
            (Frame(a), Frame(b)) | (Anim(a), Anim(b)) => (a != b).then_some(Repair::Remedy),
            (Int(_), Bool) => Some(Repair::ExactAs),
            (Int(_), Fx | Px | FixedLit) => Some(Repair::Rounded),
            (w, g) if numeric(w) && numeric(g) => None,
            (Enum(a), Enum(b))
            | (Union(a), Union(b))
            | (Record(a), Record(b))
            | (Kind(a), Kind(b)) => (a != b).then_some(Repair::Remedy),
            (Protocol(p), Kind(k)) => (!self.conforms(k, p)).then_some(Repair::Remedy),
            (Protocol(a), Protocol(b)) => (a != b && a != "Actor").then_some(Repair::Remedy),
            (Asset(a), Asset(b)) => (a != b).then_some(Repair::Remedy),
            // Two arrays of different lengths, at any level of nesting; a
            // length the checker does not know is compared with none. Then
            // their elements, as a value is judged (review rv58 F6:
            // `cave.Map[2]` into `forest.Map[2]` was clean), but repaired
            // by the author alone, since no `as` converts an array; numbers
            // among themselves stay unjudged, as above.
            (Array(w, n), Array(g, m)) => match (n, m) {
                (Some(n), Some(m)) if n != m => Some(Repair::Length),
                _ => match self.mismatch(w, g)? {
                    Repair::Length => Some(Repair::Length),
                    _ => Some(Repair::Remedy),
                },
            },
            (Array(..) | Ring(..), _) | (_, Array(..) | Ring(..)) => None,
            // A `vel2` widens into a `v2` as `fx` into `px`; a `v2` into a
            // `vel2` would drop each component's high bits, and no `as`
            // converts a vector (04 §6; review rv36 F3: `vel = pos` checked
            // clean and kept the low bits).
            (V2, Vel2) => None,
            (Vel2, V2) => Some(Repair::Components),
            (w, g) if same_kind(w, g) => None,
            _ => Some(Repair::Remedy),
        }
    }

    /// Whether kind `k` conforms to protocol `p`; every kind conforms to
    /// the root `Actor`.
    fn conforms(&self, k: &str, p: &str) -> bool {
        p == "Actor"
            || self
                .syms
                .kinds
                .get(k)
                .is_some_and(|s| s.conforms.contains(&p))
    }

    /// Whether `e`, of type `got`, cannot stand where `want` is expected:
    /// a named optional reference passed or stored where a plain one is
    /// expected (optional_escapes.rs, reported here), or a value the
    /// elaborator refuses (`fit`'s D-TYPE-MISMATCH, not reported here).
    pub fn refused_value(&mut self, want: &Ty, got: &Ty, e: Expr<'a>) -> bool {
        if let (Ty::Index(..), Ty::IntLit(_)) = (want, got) {
            return false;
        }
        if self.optional_reference_escapes(want, got, e) {
            return true;
        }
        let none = is_none(e) && !matches!(want, Ty::Optional(_) | Ty::Unknown | Ty::Unit);
        none || self.mismatch(want, got).is_some()
    }

    /// Whether `x op= value` holds `none` (itself or among an `if`'s
    /// literal values) beside a place of type `target` that is not
    /// optional: the elaborator's D-TYPE-MISMATCH (review rv60 F3, rv64b
    /// F5).
    #[inline(never)]
    pub fn compound_none(&mut self, target: &Ty, value: Expr<'a>) -> bool {
        !matches!(target, Ty::Optional(_) | Ty::Unknown | Ty::Unit)
            && !self.literal_nones(value).is_empty()
    }
}

/// D-TYPE-MISMATCH's remedy for fixed-point literal `lit` where integer
/// type `t` is expected: an integer, naming the one `lit` rounds to where
/// `lit` is a single literal, or where `t` cannot hold that one, the
/// nearest it holds (review rv37 F10: `255.5` in a `u8` rounded to 256).
pub(crate) fn literal_remedy(lit: &str, t: IntTy) -> String {
    match crate::write::rounded_integer(lit) {
        Some(n) if (t.min()..=t.max()).contains(&n) => {
            format!("write an integer: {lit} rounds to {n}")
        }
        Some(n) => format!(
            "write an integer {t} holds: {lit} rounds to {n}, beyond {t}; the nearest is {}",
            n.clamp(t.min(), t.max())
        ),
        None => "write an integer".to_owned(),
    }
}

/// Whether `e` is the literal `none`.
pub(crate) fn is_none(e: Expr<'_>) -> bool {
    matches!(e, Expr::Literal(l) if l.kind() == ldh_syntax::ast::LitKind::None)
}

/// Two types of one kind that `mismatch` does not compare further.
fn same_kind(a: &Ty, b: &Ty) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}
