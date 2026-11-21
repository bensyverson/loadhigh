//! A stored template's hole that is an element of a base at an index
//! (04 Revision 1130; leaf jhPZgQ): a top-level `let` array's or a
//! table's element (in ROM), or a `var` array's (at a fixed address), at
//! an index read when shown from a fixed address or copied when stored,
//! as ldh-interp text_store.rs ▸ find_source keeps it: a `Step::Index` of
//! a base read when shown, or of the `let`'s value, at the index's
//! source. ldh-gb textstore.asm's piece 13 computes the place when shown.

use ldh_ir::ast::{self, ExprKind, Name};
use ldh_ir::lir::{ElemBase, ElemIndex};

use crate::LowerError;
use crate::arrays::Held;
use crate::code::Lower;
use crate::composite::{field_range, is_composite, leaves, size};
use crate::model::Model;
use crate::statics::Statics;
use crate::text_statics::place_address;
use crate::text_store::{Shape, read_piece};
use ldh_ir::ast::Origin;
use ldh_ir::lir::DescPiece;

/// An element hole's place: the piece's [`ElemBase`] (a table's
/// unnumbered key, numbered with the code's, arrays.rs ▸ number_tables),
/// offset and stride, and its index.
pub(crate) struct ElemPlace<'e> {
    pub base: ElemBase,
    pub offset: u16,
    pub stride: u16,
    pub index: IndexOf<'e>,
}

/// How an element hole's index is read.
pub(crate) enum IndexOf<'e> {
    /// A constant, already in the offset.
    None,
    /// Read when shown from a fixed address.
    At { address: u16, wide: bool },
    /// Computed when stored and copied (`wide` a `u16`).
    Copy { value: &'e ast::Expr, wide: bool },
}

impl IndexOf<'_> {
    /// The piece's index, a copied one at `offset` into the copies.
    pub(crate) fn piece(&self, offset: u8) -> ElemIndex {
        match *self {
            IndexOf::None => ElemIndex::None,
            IndexOf::At { address, wide } => ElemIndex::At { address, wide },
            IndexOf::Copy { wide, .. } => ElemIndex::Copy { offset, wide },
        }
    }
}

/// Where the elements hole `e` reads are, or None when `e` is no element
/// of a base this piece takes. `copies` says whether an index may be
/// copied (a start value has no copies); `scene` is the running scene's
/// index for an owner's field. Err names what is refused.
pub(crate) fn elem_place<'e>(
    m: &Model<'_>,
    statics: &Statics,
    scene: Option<usize>,
    e: &'e ast::Expr,
    copies: bool,
) -> Result<Option<ElemPlace<'e>>, String> {
    let p = m.p;
    match &e.kind {
        ExprKind::Convert { .. } => Ok(None),
        ExprKind::Field { base, field } if is_composite(&base.ty) => {
            let Some(mut at) = elem_place(m, statics, scene, base, copies)? else {
                return Ok(None);
            };
            at.offset += field_offset(m, &base.ty, *field).ok_or("an element's field")?;
            Ok(Some(at))
        }
        // A row value's field: its table's subscript by it (03 ▸ Tables).
        ExprKind::Field { base, field } => {
            let ast::Type::Row(t, _) = base.ty else {
                return Ok(None);
            };
            let record = ast::Type::Record(p.tables[t.index()].record);
            let offset = field_offset(m, &record, *field).ok_or("a row's field")?;
            let stride = stride(m, &record)?;
            let index = index_of(m, statics, scene, base, copies)?;
            Ok(Some(ElemPlace {
                base: ElemBase::Table(Held::Table(t.index()).key(p)),
                offset,
                stride,
                index,
            }))
        }
        ExprKind::Index { base, index } => {
            let (root, elem) = match (&base.kind, &base.ty) {
                (ExprKind::Name(Name::Table(t)), _) => (
                    ElemBase::Table(Held::Table(t.index()).key(p)),
                    ast::Type::Record(p.tables[t.index()].record),
                ),
                (ExprKind::Name(Name::Global(g)), ast::Type::Array(elem, _))
                    if !statics.vars.contains_key(&g.0) =>
                {
                    let folds = p.globals[g.index()]
                        .value
                        .as_ref()
                        .and_then(|v| crate::composite::fold_leaves_in(p, v, m.refs))
                        .is_some();
                    if !folds {
                        return Err("a top-level `let` it cannot fold".into());
                    }
                    (
                        ElemBase::Table(Held::Global(g.index()).key(p)),
                        (**elem).clone(),
                    )
                }
                (_, ast::Type::Array(elem, _)) => match place_address(m, statics, scene, base) {
                    Some(a) => (ElemBase::Abs(a), (**elem).clone()),
                    None => return Ok(None),
                },
                _ => return Ok(None),
            };
            let stride = stride(m, &elem)?;
            let mut offset = 0;
            let index = match crate::fold::fold(p, index) {
                Some(i) => {
                    let i = u16::try_from(i.raw()).map_err(|_| "an index past 65535")?;
                    offset = i
                        .checked_mul(stride)
                        .ok_or("an element past 65535 bytes in")?;
                    IndexOf::None
                }
                None => index_of(m, statics, scene, index, copies)?,
            };
            Ok(Some(ElemPlace {
                base: root,
                offset,
                stride,
                index,
            }))
        }
        _ => Ok(None),
    }
}

/// The bytes one element of type `t` takes.
fn stride(m: &Model<'_>, t: &ast::Type) -> Result<u16, String> {
    leaves(m.p, t, m.refs)
        .map(|l| size(&l))
        .ok_or_else(|| "an element whose type has no leaves".into())
}

/// The offset of field `f` of a value of type `t`.
fn field_offset(m: &Model<'_>, t: &ast::Type, f: ast::FieldIx) -> Option<u16> {
    let all = leaves(m.p, t, m.refs)?;
    let r = field_range(m.p, t, f, m.refs)?;
    all.get(r.start).map(|l| l.rel)
}

/// How index `e` is read: from its fixed place when shown, or copied when
/// stored where the interpreter takes it then (a local, a parameter, or a
/// computed expression).
fn index_of<'e>(
    m: &Model<'_>,
    statics: &Statics,
    scene: Option<usize>,
    e: &'e ast::Expr,
    copies: bool,
) -> Result<IndexOf<'e>, String> {
    let wide = match &e.ty {
        ast::Type::Scalar(ldh_tables::Scalar::U8) => false,
        ast::Type::Scalar(ldh_tables::Scalar::U16) => true,
        ast::Type::Index(_, w) | ast::Type::Row(_, w) => *w == ast::IndexWidth::U16,
        _ => return Err("an element's index of a type other than `u8` or `u16`".into()),
    };
    if let Some(address) = place_address(m, statics, scene, e) {
        return Ok(IndexOf::At { address, wide });
    }
    if !copies {
        return Err("a top-level template's hole at an index that is not a `var`".into());
    }
    if crate::text_store::read_when_shown(m.p, e) {
        return Err(
            "a stored template's hole at an index read when shown that is not a `var` or a field of one"
                .into(),
        );
    }
    Ok(IndexOf::Copy { value: e, wide })
}

/// An element hole's piece, showing it as `shape`, its index copied (if
/// it is) at `offset` into the copies.
pub(crate) fn elem_piece(
    place: &crate::text_elems::ElemPlace<'_>,
    shape: Shape,
    offset: u8,
) -> DescPiece {
    DescPiece::Elem {
        at: ldh_ir::lir::ElemAt {
            base: place.base,
            offset: place.offset,
            stride: place.stride,
            index: place.index.piece(offset),
        },
        shown: Box::new(read_piece(shape, 0)),
    }
}

impl Lower<'_> {
    /// Whether `value` is an element hole [`crate::text_elems::elem_place`]
    /// takes; `Err` where it is refused by name.
    pub(crate) fn elem_hole(&self, value: &ast::Expr, o: &Origin) -> Result<bool, LowerError> {
        let scene = self.shown_scene();
        crate::text_elems::elem_place(self.m, self.statics, scene, value, true)
            .map(|p| p.is_some())
            .map_err(|w| self.unsupported(&w, o))
    }

    /// Element hole `value`'s piece, showing it as `shape`, with its index
    /// copied at `offset` into the copies if it is copied; and that index
    /// and whether it is a `u16`.
    #[allow(clippy::type_complexity)]
    pub(crate) fn elem_piece<'e>(
        &self,
        value: &'e ast::Expr,
        shape: Shape,
        offset: u8,
        o: &Origin,
    ) -> Result<(DescPiece, Option<(&'e ast::Expr, bool)>), LowerError> {
        let scene = self.shown_scene();
        let place = crate::text_elems::elem_place(self.m, self.statics, scene, value, true)
            .map_err(|w| self.unsupported(&w, o))?
            .ok_or_else(|| LowerError::Internal("an element hole with no place".into()))?;
        let copied = match place.index {
            crate::text_elems::IndexOf::Copy { value, wide } => Some((value, wide)),
            _ => None,
        };
        Ok((elem_piece(&place, shape, offset), copied))
    }
}
