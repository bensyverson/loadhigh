//! Records and vectors as their scalar leaves: a `v2` is two `px`, a
//! `vel2` two `fx`, a record its fields' leaves in declaration order, each
//! placed after the last (patterns.md §8's field rule; the frozen platformer
//! layout's `vel` and `body`). Every row the lowering emits for one moves a
//! leaf at a time: M1's copy, the Store rows, and C14's n-byte compare
//! (Errata 11).

use std::ops::Range;

use ldh_ir::ast::{self, ExprKind, Name};
use ldh_tables::{Scalar, Value};

use crate::fold::fold;
use crate::refs::RefForm;

/// One scalar of a composite value: its offset from the value's first
/// byte, its type, and its path below the value (`.x`, `.body.grounded`;
/// empty for a scalar value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Leaf {
    pub rel: u16,
    pub ty: Scalar,
    pub path: String,
    /// False for a map value, which the trace leaves out (layout_map.rs).
    pub traced: bool,
}

/// The leaves of a value of type `t`, a reference's in the form `refs`,
/// or None for a type this edition's lowering keeps in no slot (text,
/// optionals other than references, rings; an array of references in the
/// checked form).
pub(crate) fn leaves(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Option<Vec<Leaf>> {
    let mut out = Vec::new();
    let mut at = 0;
    push(p, t, "", refs, &mut at, &mut out)?;
    Some(out)
}

fn push(
    p: &ast::Program,
    t: &ast::Type,
    path: &str,
    refs: RefForm,
    at: &mut u16,
    out: &mut Vec<Leaf>,
) -> Option<()> {
    let mut leaf = |ty: Scalar, path: String, at: &mut u16, traced: bool| {
        out.push(Leaf {
            rel: *at,
            ty,
            path,
            traced,
        });
        *at += ty.bytes() as u16;
    };
    let mut one = |ty: Scalar, path: String, at: &mut u16| leaf(ty, path, at, true);
    match t {
        ast::Type::Scalar(s) => one(*s, path.to_owned(), at),
        ast::Type::Enum(_)
        | ast::Type::Dir
        | ast::Type::Tile(_)
        | ast::Type::Frame(_)
        | ast::Type::Anim(_) => one(Scalar::U8, path.to_owned(), at),
        // A map value is an asset, which the trace leaves out (ldh-interp
        // value.rs ▸ Storage::Asset; trace.rs ▸ flatten).
        ast::Type::Map(_) | ast::Type::Asset(ast::AssetKind::Map) => {
            leaf(Scalar::U8, path.to_owned(), at, false)
        }
        // `props_at`'s result: a `bool` a tile property (maps.rs).
        ast::Type::TileProps => {
            for name in &p.tile_props {
                one(Scalar::Bool, format!("{path}.{name}"), at);
            }
        }
        ast::Type::V2 | ast::Type::Vel2 => {
            let ty = if matches!(t, ast::Type::V2) {
                Scalar::Px
            } else {
                Scalar::Fx
            };
            one(ty, format!("{path}.x"), at);
            one(ty, format!("{path}.y"), at);
        }
        ast::Type::Record(r) => {
            for f in &p.records[r.index()].fields {
                push(p, &f.ty, &format!("{path}.{}", f.name), refs, at, out)?;
            }
        }
        // A reference to an actor is its slot's address, `none` 0 (06 ▸
        // Data layout: "a protocol-typed reference is then the slot
        // address alone"; patterns.md Errata 39), and in the checked form
        // the slot's generation it saw after it (refs.rs; Errata 61), both
        // of which the trace leaves out (ldh-interp value.rs ▸
        // Storage::Actor).
        t if crate::refs::is_ref(t) => {
            leaf(Scalar::U16, path.to_owned(), at, false);
            if refs == RefForm::Checked {
                leaf(Scalar::U8, format!("{path}.gen"), at, false);
            }
        }
        // An array of scalars, its elements one after another (patterns.md
        // Errata 46), which the trace leaves out: the record has no form
        // for an array (06 ▸ Trace format ▸ Sound in the trace). Its
        // elements are one scalar apart, with no room for a reference's
        // generation.
        ast::Type::Array(elem, _) if refs == RefForm::Checked && crate::refs::is_ref(elem) => {
            return None;
        }
        ast::Type::Array(elem, n) => {
            let ty = crate::expr::scalar(elem)?;
            for i in 0..*n {
                leaf(ty, format!("{path}[{i}]"), at, false);
            }
        }
        _ => return None,
    }
    Some(())
}

/// An array type's element scalar and length, where its elements are
/// scalars (or enums).
pub(crate) fn array_of(t: &ast::Type) -> Option<(Scalar, u32)> {
    match t {
        ast::Type::Array(elem, n) => Some((crate::expr::scalar(elem)?, *n)),
        _ => None,
    }
}

/// The bytes a value of these leaves takes.
pub(crate) fn size(leaves: &[Leaf]) -> u16 {
    leaves.last().map_or(0, |l| l.rel + l.ty.bytes() as u16)
}

/// Whether a type is held as more than one leaf, or as a record.
pub(crate) fn is_composite(t: &ast::Type) -> bool {
    matches!(
        t,
        ast::Type::V2 | ast::Type::Vel2 | ast::Type::Record(_) | ast::Type::TileProps
    )
}

/// Which of `t`'s leaves field `f` of a `t` is.
pub(crate) fn field_range(
    p: &ast::Program,
    t: &ast::Type,
    f: ast::FieldIx,
    refs: RefForm,
) -> Option<Range<usize>> {
    match t {
        ast::Type::V2 | ast::Type::Vel2 => (f.index() < 2).then(|| f.index()..f.index() + 1),
        ast::Type::TileProps => (f.index() < p.tile_props.len()).then(|| f.index()..f.index() + 1),
        ast::Type::Record(r) => {
            let fields = &p.records[r.index()].fields;
            let mut start = 0;
            for (i, fd) in fields.iter().enumerate() {
                let n = leaves(p, &fd.ty, refs)?.len();
                if i == f.index() {
                    return Some(start..start + n);
                }
                start += n;
            }
            None
        }
        _ => None,
    }
}

/// The expression a left-out argument's default stands for (a record
/// field's, a union payload field's or a parameter's), elaborated in its
/// declaration's scope.
pub(crate) fn default_of<'p>(p: &'p ast::Program, d: &ast::DefaultOf) -> Option<&'p ast::Expr> {
    match d {
        ast::DefaultOf::Field(r, f) => p.records[r.index()].fields[f.index()].default.as_ref(),
        ast::DefaultOf::Param(c, i) => p.callables[c.index()].params[i.index()].default.as_ref(),
        ast::DefaultOf::Payload(u, v, f) => p.unions[u.index()].variants[v.index()].fields
            [f.index()]
        .default
        .as_ref(),
    }
}

/// A constant composite (or scalar) value as its leaves' values: a record
/// construction or a vector of constants, or a top-level `let` of one.
pub(crate) fn fold_leaves(p: &ast::Program, e: &ast::Expr) -> Option<Vec<Value>> {
    fold_leaves_in(p, e, RefForm::Address)
}

/// [`fold_leaves`] where a reference's `none` takes the leaves of the
/// form `refs`: its address 0, and in the checked form a generation 0.
pub(crate) fn fold_leaves_in(p: &ast::Program, e: &ast::Expr, refs: RefForm) -> Option<Vec<Value>> {
    fold_leaves_at(p, e, refs, 16)
}

fn fold_leaves_at(p: &ast::Program, e: &ast::Expr, refs: RefForm, depth: u8) -> Option<Vec<Value>> {
    let depth = depth.checked_sub(1)?;
    match &e.kind {
        ExprKind::None if crate::refs::is_ref(&e.ty) => Some(match refs {
            RefForm::Address => vec![Value::new(0, Scalar::U16)],
            RefForm::Checked => vec![Value::new(0, Scalar::U16), Value::new(0, Scalar::U8)],
        }),
        ExprKind::Record { fields, .. } => {
            let mut out = Vec::new();
            for f in fields {
                out.extend(fold_leaves_at(p, f, refs, depth)?);
            }
            Some(out)
        }
        ExprKind::Vector { x, y } => Some(vec![fold(p, x)?, fold(p, y)?]),
        ExprKind::Array(items) if array_of(&e.ty).is_some() => {
            items.iter().map(|i| fold(p, i)).collect()
        }
        ExprKind::Default(d) => fold_leaves_at(p, default_of(p, d)?, refs, depth),
        ExprKind::Name(Name::Global(g)) if is_composite(&e.ty) || array_of(&e.ty).is_some() => {
            let d = &p.globals[g.index()];
            if d.mutability == ast::Mutability::Var {
                return None;
            }
            fold_leaves_at(p, d.value.as_ref()?, refs, depth)
        }
        _ if is_composite(&e.ty) || array_of(&e.ty).is_some() => None,
        _ => fold(p, e).map(|v| vec![v]),
    }
}
