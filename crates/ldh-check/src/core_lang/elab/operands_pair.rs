//! `operands` on two typed values (04 §6's rows): one scalar type, two
//! integers compared by value, `fx` with `px`, vectors componentwise and
//! scaled, a `Dir` as a unit `v2` under `* /` and beside a vector under
//! `+ -` (04:80, 04:81; an explicit `DirUnit` node, while a comparison
//! still compares tags),
//! equality of one non-numeric type, and every refusal: D-MIXED-TYPES,
//! question 368's pairs with no row, a vector beside the wrong operand,
//! bitwise operators and `%` on integers only, D-DIVIDE-BY-ZERO,
//! D-UNION-EQUALITY and D-TEXT-EQUALITY. Each conversion is a node; each binary node carries
//! its row (part 12 ▸ The typed AST, guarantee 4).

use ldh_ir::ast::{
    AssetKind, BinaryOp, Conversion, Expr as Typed, ExprKind as TKind, Hidden, Link, Operands,
    Type, Vector, WrapOp,
};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::{BinOp, SatOp, Scalar, one_type};

use super::collection_compare::collection;
use super::decls::int_ty;
use super::fit::convert;
use super::operands::{At, number};
use super::report::{Expected, Repair, Shape};
use super::text_compare::{TextHeld, beside_none, text_or_optional};
use super::{Elab, Site, Val, Work};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn typed_pair(&mut self, at: &At, l: Typed, r: Typed) -> Val {
        if at.equality()
            && let Some(v) = self.equality(&l, &r)
        {
            return v.into_val(self, at, l, r);
        }
        // An ordering refuses the pairs `==` refuses as two collections'
        // (question 785 (a): one rule for places and comparisons; review
        // rv169 F3), before they are read as integers.
        if at.compares() && two_collections(&l.ty, &r.ty) {
            return Equal::TwoAssets.into_val(self, at, l, r);
        }
        // A typed index or row is its integer to every number rule.
        let (l, r) = (as_integer(l), as_integer(r));
        // A `Dir` under `* /` (and `*%`) is its unit `v2` (04:81), and
        // under `+ -` (and `+% -% +| -|`) only beside a vector (04:80;
        // rulings ▸ Sixtieth round: `d + 1` is refused at the `Dir`, 04:88);
        // `2 / d` is refused as no row, below.
        let dir_div = at.op == SOp::Div && number(&l.ty) && r.ty == Type::Dir;
        let vectorish = |t: &Type| matches!(t, Type::V2 | Type::Vel2 | Type::Dir);
        let unit = (at.scales() && !dir_div) || (at.sums() && vectorish(&l.ty) && vectorish(&r.ty));
        let (l, r) = if unit {
            (dir_unit(l), dir_unit(r))
        } else {
            (l, r)
        };
        if (at.bitwise() || at.op == SOp::Rem)
            && let Some(wrong) = [&l, &r].into_iter().find(|e| refused_bits(at, &e.ty))
        {
            let why = self.not_an_integer(&at.text, wrong);
            return Val::unknown(at.whole, why);
        }
        match (vector(&l.ty), vector(&r.ty)) {
            _ if number(&l.ty) && number(&r.ty) => self.scalar_pair(at, l, r),
            (Some(a), Some(b)) => self.vectors(at, (l, a), (r, b)),
            (Some(v), None) if number(&r.ty) => self.vector_scalar(at, (l, v), r, false),
            (None, Some(v)) if number(&l.ty) => self.vector_scalar(at, (r, v), l, true),
            _ if l.ty == Type::BOOL && r.ty == Type::BOOL && at.equality() => {
                let row = Operands::Scalar(Scalar::Bool);
                Val::Typed(node(at, binary_op(at.op), row, Type::BOOL, (l, r)))
            }
            _ => {
                let why = self.no_row(at, &l, &r);
                Val::unknown(at.whole, why)
            }
        }
    }

    /// Two numbers: one type, `fx` with `px` in `px`, two integers of two
    /// types compared by value; D-MIXED-TYPES otherwise.
    fn scalar_pair(&mut self, at: &At, l: Typed, r: Typed) -> Val {
        let (Type::Scalar(a), Type::Scalar(b)) = (l.ty.clone(), r.ty.clone()) else {
            unreachable!("two numbers")
        };
        if at.compares() && a.integer() && b.integer() && a != b {
            let row = Operands::Compare { lhs: a, rhs: b };
            return Val::Typed(node(at, binary_op(at.op), row, Type::BOOL, (l, r)));
        }
        let t = match one_type::common(BinOp::Add, a, b) {
            Ok(t) => t,
            Err(_) if compound_widens(at, a, b) => a,
            Err(_) => {
                let why = self.mixed_types(at, &l, &r);
                return Val::unknown(at.whole, why);
            }
        };
        let widen = |e: Typed| {
            if e.ty == Type::Scalar(t) {
                e
            } else {
                convert(e, Conversion::Widen, Type::Scalar(t))
            }
        };
        let (l, r) = (widen(l), widen(r));
        if let Some(why) = self.divides_by_zero(at, &r) {
            return Val::unknown(at.whole, why);
        }
        let ty = if at.compares() {
            Type::BOOL
        } else {
            Type::Scalar(t)
        };
        Val::Typed(node(at, binary_op(at.op), Operands::Scalar(t), ty, (l, r)))
    }

    /// Two vectors: `+ -` (and their wraps and saturations) componentwise,
    /// a `vel2` widened beside a `v2`; `==` and `!=` of one vector type;
    /// nothing multiplies or divides two.
    fn vectors(&mut self, at: &At, (l, a): (Typed, Vector), (r, b): (Typed, Vector)) -> Val {
        if at.sums() {
            let t = if a == Vector::Vel2 && b == Vector::Vel2 {
                Vector::Vel2
            } else {
                Vector::V2
            };
            let (l, r) = (to_vector(l, t), to_vector(r, t));
            let ty = vector_type(t);
            return Val::Typed(node(at, binary_op(at.op), Operands::Vector(t), ty, (l, r)));
        }
        if at.equality() && a == b {
            let row = Operands::Vector(a);
            return Val::Typed(node(at, binary_op(at.op), row, Type::BOOL, (l, r)));
        }
        let why = if at.scales() {
            self.vector_operand(at, &r, None, &l, false)
        } else {
            self.no_row(at, &l, &r)
        };
        Val::unknown(at.whole, why)
    }

    /// Vector `v` beside scalar `s` (on the left where `s_left`): scaled
    /// under `* /` by the scalar rows, its component's row deciding the
    /// vector (`vel2 * px` is a `v2`); a scalar before a vector under `/`
    /// or `-`, or beside one under any other operator, refused.
    fn vector_scalar(&mut self, at: &At, (v, vt): (Typed, Vector), s: Typed, s_left: bool) -> Val {
        let scale = at.scales() && !(s_left && at.op == SOp::Div);
        if !scale {
            let why = if s_left && at.op == SOp::Div {
                self.vector_operand(at, &v, None, &s, false)
            } else {
                let want = vector_type(vt);
                self.vector_operand(at, &s, Some(&want), &v, s_left)
            };
            return Val::unknown(at.whole, why);
        }
        let component = match vt {
            Vector::V2 => Scalar::Px,
            Vector::Vel2 => Scalar::Fx,
        };
        let Type::Scalar(st) = s.ty else {
            unreachable!("a scalar")
        };
        let t = match one_type::common(BinOp::Mul, component, st) {
            Ok(t) => t,
            Err(_) => {
                let (l, r) = if s_left { (&s, &v) } else { (&v, &s) };
                let why = self.mixed_types(at, l, r);
                return Val::unknown(at.whole, why);
            }
        };
        let vt = if t == Scalar::Px { Vector::V2 } else { vt };
        let v = to_vector(v, vt);
        if let Some(why) = self.divides_by_zero(at, &s) {
            return Val::unknown(at.whole, why);
        }
        // The vector is the left operand of the row (`16 * d` is `d * 16`);
        // operands are pure, so the order is not observable.
        let row = Operands::VectorScalar(vt, st);
        Val::Typed(node(at, binary_op(at.op), row, vector_type(vt), (v, s)))
    }

    /// `==` or `!=` on two values that are not two numbers, two vectors or
    /// two `bool`s: equality of one type, an optional beside its value, two
    /// actor references, two map handles, the refusal of two arrays or
    /// rings; None to judge them as numbers.
    fn equality(&mut self, l: &Typed, r: &Typed) -> Option<Equal> {
        let plain =
            |t: &Type| matches!(t, Type::Scalar(_) | Type::V2 | Type::Vel2 | Type::Index(..));
        let reference = |t: &Type| match t {
            Type::Optional(i) => matches!(**i, Type::Kind(_) | Type::Protocol(_)),
            t => matches!(t, Type::Kind(_) | Type::Protocol(_)),
        };
        match (&l.ty, &r.ty) {
            (a, b) if a == b && plain(a) => None,
            (a, b) if collection(a) && collection(b) => Some(Equal::Collection),
            (Type::Union(_), _) | (_, Type::Union(_)) if l.ty == r.ty => Some(Equal::Union),
            // Two texts, or an optional one beside a text: refused (rulings
            // ▸ Ninety-second round 3); beside `none`, a presence test.
            (a, b) if text_or_optional(a) && text_or_optional(b) && !beside_none(l, r) => {
                Some(Equal::Text)
            }
            (a, b) if a == b => Some(Equal::Of(a.clone())),
            (Type::Optional(g), b) if **g == *b => Some(Equal::SomeRight(l.ty.clone())),
            (a, Type::Optional(g)) if **g == *a => Some(Equal::SomeLeft(r.ty.clone())),
            // Two references compare by identity, whatever each is seen
            // as (04 §6): the left's type names the row.
            (a, b) if reference(a) && reference(b) => Some(Equal::Of(a.clone())),
            // Map handles compare by identity whatever their tilesets, so
            // maps of two tilesets are simply unequal (rulings ▸
            // Sixty-eighth round 1): the row is the bare `map` holding both.
            (a, b) if map_handle(a) && map_handle(b) => {
                Some(Equal::Of(Type::Asset(AssetKind::Map)))
            }
            (a, b) if two_collections(a, b) => Some(Equal::TwoAssets),
            (Type::Tile(x), Type::Tile(y))
            | (Type::Frame(x), Type::Frame(y))
            | (Type::Anim(x), Type::Anim(y))
                if x != y =>
            {
                Some(Equal::TwoAssets)
            }
            (Type::Union(_), _) | (_, Type::Union(_)) => Some(Equal::UnionBeside),
            _ => None,
        }
    }

    /// D-TYPE-MISMATCH at a side of `at`, a union compared with a value of
    /// another type, worded as union_eq.rs ▸ compared_mismatch words it:
    /// the subject is the left side unless that is a variant written out,
    /// and the other side is reported as a comparison with it.
    fn union_beside(&mut self, at: &At, l: &Typed, r: &Typed) -> super::Reported {
        let written_variant =
            |e: &Typed| matches!(e.kind, TKind::Variant { .. } | TKind::Member(_));
        let (subject, other) = if written_variant(l) { (r, l) } else { (l, r) };
        let want = Expected::Type(&subject.ty);
        let got = Work::Known(other.ty.clone());
        let subject_text = self.text(self.parenthesized_origin(subject.origin));
        let site = Site::compared(subject_text, at.misuse());
        let shown = self.parenthesized_origin(other.origin);
        let shape = Shape::of(&other.kind);
        self.mismatch(want, &got, shown, &site, (Repair::Convert, shape))
    }
}

/// What an equality of `l` and `r` is.
enum Equal {
    Of(Type),
    /// An optional beside its value on the right: the value becomes one.
    SomeRight(Type),
    SomeLeft(Type),
    /// Frames, tiles or rows of two assets (04 §6; question 408), or an
    /// index beside a row or another collection's index (question 785).
    TwoAssets,
    Union,
    /// A union beside a value of another type.
    UnionBeside,
    /// Two texts, D-TEXT-EQUALITY (text_compare.rs).
    Text,
    /// Two arrays or rings, which 04 §6 gives no row
    /// (collection_compare.rs).
    Collection,
}

impl Equal {
    fn into_val(self, elab: &mut Elab<'_, '_>, at: &At, l: Typed, r: Typed) -> Val {
        let op = binary_op(at.op);
        let (row, l, r) = match self {
            Equal::Of(t) => (t, l, r),
            Equal::SomeRight(t) => {
                let r = convert(r, Conversion::Some, t.clone());
                (t, l, r)
            }
            Equal::SomeLeft(t) => {
                let l = convert(l, Conversion::Some, t.clone());
                (t, l, r)
            }
            Equal::TwoAssets => {
                let want = Expected::Type(&l.ty);
                let got = Work::Known(r.ty.clone());
                let repair = elab.repair(want, &got);
                let site = Site::compared(elab.text(l.origin), at.misuse());
                let why = elab.mismatch(want, &got, r.origin, &site, (repair, Shape::of(&r.kind)));
                return Val::unknown(at.whole, why);
            }
            // union_compare.rs refuses it first, a comparison's level
            // being the bottom of its chain.
            Equal::Union => {
                let why = elab.defect(
                    at.whole,
                    "a union compared above a chain's bottom".to_owned(),
                );
                return Val::unknown(at.whole, why);
            }
            Equal::UnionBeside => {
                let why = elab.union_beside(at, &l, &r);
                return Val::unknown(at.whole, why);
            }
            Equal::Collection => return elab.collection_compared(at, l, r),
            Equal::Text => return elab.text_compared(at, TextHeld::Value),
        };
        Val::Typed(node(at, op, Operands::Equality(row), Type::BOOL, (l, r)))
    }
}

/// A binary node of `at`'s operator.
pub(super) fn node(
    at: &At,
    op: BinaryOp,
    row: Operands,
    ty: Type,
    (l, r): (Typed, Typed),
) -> Typed {
    Typed {
        ty,
        origin: at.whole,
        kind: TKind::Binary {
            op,
            operands: row,
            lhs: Box::new(l),
            rhs: Box::new(r),
        },
    }
}

/// The typed AST's operator for `op`. A range's bounds meet as `+`'s
/// operands do, and never reach the tree as a node.
pub(super) fn binary_op(op: SOp) -> BinaryOp {
    BinaryOp::Arith(match op {
        SOp::Add | SOp::Range | SOp::RangeIncl => BinOp::Add,
        SOp::Sub => BinOp::Sub,
        SOp::Mul => BinOp::Mul,
        SOp::Div => BinOp::Div,
        SOp::Rem => BinOp::Rem,
        SOp::Lt => BinOp::Lt,
        SOp::Le => BinOp::Le,
        SOp::Gt => BinOp::Gt,
        SOp::Ge => BinOp::Ge,
        SOp::Eq => BinOp::Eq,
        SOp::Ne => BinOp::Ne,
        SOp::BitAnd => BinOp::BitAnd,
        SOp::BitOr => BinOp::BitOr,
        SOp::BitXor => BinOp::BitXor,
        SOp::WrapAdd => return BinaryOp::Wrap(WrapOp::Add),
        SOp::WrapSub => return BinaryOp::Wrap(WrapOp::Sub),
        SOp::WrapMul => return BinaryOp::Wrap(WrapOp::Mul),
        SOp::SatAdd => return BinaryOp::Sat(SatOp::Add),
        SOp::SatSub => return BinaryOp::Sat(SatOp::Sub),
        SOp::Shl => return BinaryOp::Shl,
        SOp::Shr => return BinaryOp::Shr,
        SOp::And => return BinaryOp::And,
        SOp::Or => return BinaryOp::Or,
    })
}

/// Whether a bitwise operator (or `%`) refuses an operand of type `t`:
/// a bitwise one takes integers only, `%` no fixed point (04 §6).
pub(super) fn refused_bits(at: &At, t: &Type) -> bool {
    if at.op == SOp::Rem {
        matches!(t, Type::Scalar(s) if s.fixed())
    } else {
        !matches!(t, Type::Scalar(s) if s.integer())
    }
}

/// Whether `a` and `b` are typed values of two collections, which no
/// comparison takes: rows of two tables (question 408), and an index
/// beside another collection's index or beside a row, since an index is
/// its own collection's (03 ▸ Arrays, Tables) and a place of it refuses
/// either (question 785 (a)). A cast says the author meant the numbers.
fn two_collections(a: &Type, b: &Type) -> bool {
    match (a, b) {
        (Type::Row(x, _), Type::Row(y, _)) => x != y,
        (Type::Index(x, _), Type::Index(y, _)) => x != y,
        (Type::Index(..), Type::Row(..)) | (Type::Row(..), Type::Index(..)) => true,
        _ => false,
    }
}

/// `e` read as its integer where it is an `Index` or `Row`.
pub(super) fn as_integer(e: Typed) -> Typed {
    match e.ty {
        Type::Index(_, w) | Type::Row(_, w) => {
            convert(e, Conversion::IndexInt, Type::Scalar(w.scalar()))
        }
        _ => e,
    }
}

/// `e` made its unit `v2` where it is a `Dir`.
pub(super) fn dir_unit(e: Typed) -> Typed {
    if e.ty == Type::Dir {
        convert(e, Conversion::DirUnit, Type::V2)
    } else {
        e
    }
}

/// Whether `t` is a map handle, bare or of one tileset.
pub(super) fn map_handle(t: &Type) -> bool {
    matches!(t, Type::Asset(AssetKind::Map) | Type::Map(_))
}

fn vector(t: &Type) -> Option<Vector> {
    match t {
        Type::V2 => Some(Vector::V2),
        Type::Vel2 => Some(Vector::Vel2),
        _ => None,
    }
}

fn vector_type(v: Vector) -> Type {
    match v {
        Vector::V2 => Type::V2,
        Vector::Vel2 => Type::Vel2,
    }
}

/// `e`, a vector, as vector `t`: a `vel2` widened into a `v2`.
fn to_vector(e: Typed, t: Vector) -> Typed {
    if t == Vector::V2 && e.ty == Type::Vel2 {
        convert(e, Conversion::Vel2ToV2, Type::V2)
    } else {
        e
    }
}

/// Whether `at` is the operator of a compound assignment `x op= y` (the
/// node the desugarer made with a compound operator's origin; a copy's,
/// such as clamp's inner `max`, does not widen) whose integer place type
/// `place` holds all of right side type `value`'s values: `y` then widens
/// to `x`'s type, as a plain store does (rulings ▸ Sixty-fourth round 1,
/// Fifty-ninth round 1; 04 §6 ▸ compound assignment). Every compound
/// operator reaching here is one type in and out; a shift never does.
fn compound_widens(at: &At, place: Scalar, value: Scalar) -> bool {
    at.whole.link == Link::Hidden(Hidden::CompoundOperator)
        && !at.compares()
        && place.integer()
        && value.integer()
        && int_ty(value).fits_in(int_ty(place))
}
