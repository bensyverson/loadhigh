//! Records and vectors as their scalar leaves: a `v2` is two `px`, a
//! `vel2` two `fx`, a record its fields' leaves in declaration order, each
//! placed after the last (patterns.md §8's field rule; the frozen platformer
//! layout's `vel` and `body`). Every row the lowering emits for one moves a
//! leaf at a time: M1's copy, the Store rows, and C14's n-byte compare
//! (Errata 11).

use std::ops::Range;

use ldh_ir::ast::{self, ExprKind, Name};
use ldh_tables::{Scalar, Value};

use crate::fold::{Binders, fold_in};
use crate::refs::RefForm;

/// One scalar of a composite value: its offset from the value's first
/// byte, its type, and its path below the value (`.x`, `.body.grounded`;
/// empty for a scalar value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Leaf {
    pub rel: u16,
    pub ty: Scalar,
    pub path: String,
    /// False for a value the trace leaves out: a map, a reference, a text,
    /// a ring, a union's raw payload bytes (layout_map.rs).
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
        ast::Type::Index(_, w) | ast::Type::Row(_, w) => one(w.scalar(), path.to_owned(), at),
        // A stored text: its descriptor's number, then its copies, which
        // the trace leaves out (text_store.rs; 06 ▸ Trace format holds no
        // text).
        ast::Type::Text => {
            leaf(Scalar::U16, path.to_owned(), at, false);
            for i in 0..crate::text_store::copy_bytes() {
                leaf(Scalar::U8, format!("{path}.#t{i}"), at, false);
            }
        }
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
        // Errata 46), each a leaf the trace carries where it carries the
        // element's type outside an array (06 ▸ Trace format; rulings ▸
        // Hundred-eighteenth round 1). Its elements are one scalar apart,
        // with no room for a reference's generation.
        ast::Type::Array(elem, _) if refs == RefForm::Checked && crate::refs::is_ref(elem) => {
            return None;
        }
        ast::Type::Array(elem, n) => {
            if let Some(ty) = crate::expr::scalar(elem) {
                let traced = traced_scalar(elem);
                for i in 0..*n {
                    leaf(ty, format!("{path}[{i}]"), at, traced);
                }
                return Some(());
            }
            // An array of records, unions or arrays: each element's leaves
            // after the last's, the element's size apart, each traced as
            // it is in the element (patterns.md Errata 171).
            let mut one = Vec::new();
            let mut size = 0;
            push(p, elem, "", refs, &mut size, &mut one)?;
            for i in 0..*n {
                for l in &one {
                    out.push(Leaf {
                        rel: *at + l.rel,
                        ty: l.ty,
                        path: format!("{path}[{i}]{}", l.path),
                        traced: l.traced,
                    });
                }
                *at += size;
            }
        }
        // A ring outside a scene's fields (whose items rings.rs places
        // apart) is its header, the oldest item's index and the count,
        // then its N items' leaves, none traced (ldh-interp trace.rs
        // flattens no ring); rings.asm's slot arithmetic keeps N × S
        // within a byte (patterns.md Errata 211).
        ast::Type::Ring(elem, n) => {
            let mut one = Vec::new();
            let mut size = 0;
            push(p, elem, "", refs, &mut size, &mut one)?;
            if *n == 0 || *n > 128 || size == 0 || u32::from(size) * n > 256 {
                return None;
            }
            for name in ["head", "len"] {
                leaf(Scalar::U8, format!("{path}.{name}"), at, false);
            }
            for i in 0..*n {
                for l in &one {
                    out.push(Leaf {
                        rel: *at + l.rel,
                        ty: l.ty,
                        path: format!("{path}[{i}]{}", l.path),
                        traced: false,
                    });
                }
                *at += size;
            }
        }
        // A union is its tag, the variant's index, then the largest
        // payload's bytes (03 ▸ Unions; 06 ▸ Data layout; patterns.md
        // Errata 126), each byte a leaf of its own so a copy moves them
        // whatever the variant; the trace sees the payload through its
        // variant's fields instead ([`views`]).
        t if crate::unions::is_union(t) => {
            one(Scalar::U8, path.to_owned(), at);
            for i in 0..crate::unions::payload_bytes(p, t, refs)? {
                leaf(Scalar::U8, format!("{path}.#{i}"), at, false);
            }
        }
        _ => return None,
    }
    Some(())
}

/// Whether the trace carries a scalar-held element type, as [`push`]
/// marks the same type outside an array: a number, an enum, a `Dir`, a
/// tile, a frame, an animation, an index or a row; not a reference, a
/// map, a pool or a `sfx` (ldh-interp trace.rs ▸ flatten).
fn traced_scalar(t: &ast::Type) -> bool {
    matches!(
        t,
        ast::Type::Scalar(_)
            | ast::Type::Enum(_)
            | ast::Type::Dir
            | ast::Type::Tile(_)
            | ast::Type::Frame(_)
            | ast::Type::Anim(_)
            | ast::Type::Index(..)
            | ast::Type::Row(..)
    )
}

/// An array type's element scalar and length, where its elements are
/// scalars (or enums).
pub(crate) fn array_of(t: &ast::Type) -> Option<(Scalar, u32)> {
    match t {
        ast::Type::Array(elem, n) => Some((crate::expr::scalar(elem)?, *n)),
        _ => None,
    }
}

/// Whether a type is an array, of any element type.
pub(crate) fn is_array(t: &ast::Type) -> bool {
    matches!(t, ast::Type::Array(..))
}

/// Whether a type is an array whose elements are records, unions or
/// arrays (patterns.md Errata 171), or holds one.
pub(crate) fn has_compound_array(t: &ast::Type) -> bool {
    match t {
        ast::Type::Array(elem, _) => {
            crate::expr::scalar(elem).is_none() || has_compound_array(elem)
        }
        ast::Type::Optional(t) => has_compound_array(t),
        _ => false,
    }
}

/// The bytes a value of these leaves takes.
pub(crate) fn size(leaves: &[Leaf]) -> u16 {
    leaves.last().map_or(0, |l| l.rel + l.ty.bytes() as u16)
}

/// Whether a type is held as more than one leaf, or as a record, union
/// or ring.
pub(crate) fn is_composite(t: &ast::Type) -> bool {
    matches!(
        t,
        ast::Type::V2
            | ast::Type::Vel2
            | ast::Type::Record(_)
            | ast::Type::TileProps
            | ast::Type::Ring(..)
            | ast::Type::Text
    ) || crate::unions::is_union(t)
}

/// A traced value inside a union's payload, seen through its variant:
/// its offset from the value's first byte, its type, its path, and the
/// tags it waits on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct View {
    pub rel: u16,
    pub ty: Scalar,
    pub path: String,
    /// Every enclosing variant, outermost first (each tag's path below the
    /// value, and the variant): an inner union's tag path and variant alone
    /// are the same under two variants of an outer union.
    pub when: Vec<(String, u8)>,
}

/// The payload fields of every union inside a value of type `t`, for the
/// trace (06 ▸ Trace format ▸ Unions): each variant's fields at their
/// offsets past the tag, a nested union's tag among them, waiting on its
/// own union's tag. A value with no union has none.
///
/// A walk with its own stack, not a recursion, and no depth limit: the
/// language has none on how deep records and arrays nest, so a limit would
/// leave a legal union unplaced. A record or union is never entered below
/// as many levels of records and unions as the program declares of them,
/// which no acyclic type reaches (D-TYPE-HOLDS-ITSELF refuses the rest), so
/// a cycle that got here ends instead of looping.
pub(crate) fn views(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Vec<View> {
    struct Item {
        ty: ast::Type,
        path: String,
        at: u16,
        when: Vec<(String, u8)>,
        levels: usize,
    }
    let most = p.records.len() + p.unions.len();
    let mut out = Vec::new();
    let mut work = vec![Item {
        ty: t.clone(),
        path: String::new(),
        at: 0,
        when: Vec::new(),
        levels: 0,
    }];
    while let Some(Item {
        ty,
        path,
        at,
        when,
        levels,
    }) = work.pop()
    {
        let mut push = |rel: u16, ty: Scalar, path: String| {
            if !when.is_empty() {
                out.push(View {
                    rel,
                    ty,
                    path,
                    when: when.clone(),
                });
            }
        };
        // Children go on the stack in reverse, so they pop in field order.
        let mut children = Vec::new();
        match &ty {
            ast::Type::Record(r) => {
                if levels >= most {
                    continue;
                }
                let mut at = at;
                for f in &p.records[r.index()].fields {
                    children.push(Item {
                        ty: f.ty.clone(),
                        path: format!("{path}.{}", f.name),
                        at,
                        when: when.clone(),
                        levels: levels + 1,
                    });
                    at += leaves(p, &f.ty, refs).map_or(0, |l| size(&l));
                }
            }
            t if crate::unions::is_union(t) => {
                if levels >= most {
                    continue;
                }
                push(at, Scalar::U8, path.clone());
                let Some(variants) = crate::unions::variants(p, t) else {
                    continue;
                };
                for (v, fields) in variants.iter().enumerate() {
                    let mut rel = at + 1;
                    let mut inner = when.clone();
                    inner.push((path.clone(), v as u8));
                    for (name, ty) in fields {
                        children.push(Item {
                            ty: ty.clone(),
                            path: format!("{path}.{name}"),
                            at: rel,
                            when: inner.clone(),
                            levels: levels + 1,
                        });
                        rel += leaves(p, ty, refs).map_or(0, |l| size(&l));
                    }
                }
            }
            // Each element's unions, the element's size apart (an array of
            // scalars holds none).
            ast::Type::Array(elem, n) if crate::expr::scalar(elem).is_none() => {
                let size = leaves(p, elem, refs).map_or(0, |l| size(&l));
                for i in 0..*n {
                    children.push(Item {
                        ty: (**elem).clone(),
                        path: format!("{path}[{i}]"),
                        at: at + size * i as u16,
                        when: when.clone(),
                        levels,
                    });
                }
            }
            _ => {
                for l in leaves(p, &ty, refs).into_iter().flatten() {
                    if l.traced {
                        push(at + l.rel, l.ty, format!("{path}{}", l.path));
                    }
                }
            }
        }
        work.extend(children.into_iter().rev());
    }
    out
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

/// The expression a left-out argument's default stands for (ldh-ir's).
pub(crate) use ldh_ir::reach::default_of;

/// What a place of type `t` with no initializer starts as, as its leaves'
/// values (03 ▸ Records, Revision 203, and Unions, Revision 204; 04 ▸
/// Power-on, Revision 210): a record's fields at their defaults, else at
/// their own type's start, recursively; a union as its first variant, its
/// payload so; anything else zero. None where a default does not fold.
pub(crate) fn start_leaves(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Option<Vec<Value>> {
    start_at(p, t, refs, 16)
}

fn start_at(p: &ast::Program, t: &ast::Type, refs: RefForm, depth: u8) -> Option<Vec<Value>> {
    let depth = depth.checked_sub(1)?;
    let field = |ty: &ast::Type, default: Option<&ast::Expr>| match default {
        Some(d) => fold_leaves_in(p, d, refs),
        None => start_at(p, ty, refs, depth),
    };
    match t {
        ast::Type::Record(r) => {
            let mut out = Vec::new();
            for f in &p.records[r.index()].fields {
                out.extend(field(&f.ty, f.default.as_ref())?);
            }
            Some(out)
        }
        ast::Type::Union(u) => {
            let first = p.unions[u.index()].variants.first();
            let mut fields = Vec::new();
            for f in first.map_or(&[][..], |v| &v.fields) {
                fields.push(field(&f.ty, f.default.as_ref())?);
            }
            crate::unions::folded(p, t, 0, &fields, refs)
        }
        // Each element as its type starts (04 ▸ Power-on).
        ast::Type::Array(elem, n) if crate::expr::scalar(elem).is_none() => {
            let one = start_at(p, elem, refs, depth)?;
            Some(
                one.iter()
                    .cycle()
                    .take(one.len() * *n as usize)
                    .cloned()
                    .collect(),
            )
        }
        _ => Some(
            leaves(p, t, refs)?
                .iter()
                .map(|l| Value::new(0, l.ty))
                .collect(),
        ),
    }
}

/// A constant composite (or scalar) value as its leaves' values: a record
/// construction or a vector of constants, or a top-level `let` of one.
pub(crate) fn fold_leaves(p: &ast::Program, e: &ast::Expr) -> Option<Vec<Value>> {
    fold_leaves_in(p, e, RefForm::Address)
}

/// Whether `e` folds to exactly `n` leaves' numbers: a field default that
/// does not is computed by code (field_defaults.rs), and the one place
/// every reader asks, so that the slot tables and the spawn's late
/// arguments (spawn_args.rs) agree on which defaults those are.
pub(crate) fn folds_to(p: &ast::Program, e: &ast::Expr, refs: RefForm, n: usize) -> bool {
    fold_leaves_in(p, e, refs).is_some_and(|v| v.len() == n)
}

/// [`fold_leaves`] where a reference's `none` takes the leaves of the
/// form `refs`: its address 0, and in the checked form a generation 0.
pub(crate) fn fold_leaves_in(p: &ast::Program, e: &ast::Expr, refs: RefForm) -> Option<Vec<Value>> {
    fold_leaves_at(p, e, refs, 16, &[])
}

pub(crate) fn fold_leaves_at(
    p: &ast::Program,
    e: &ast::Expr,
    refs: RefForm,
    depth: u8,
    env: &Binders,
) -> Option<Vec<Value>> {
    let depth = depth.checked_sub(1)?;
    let fold = |x: &ast::Expr| fold_in(p, x, env);
    match &e.kind {
        ExprKind::None if crate::refs::is_ref(&e.ty) => Some(match refs {
            RefForm::Address => vec![Value::new(0, Scalar::U16)],
            RefForm::Checked => vec![Value::new(0, Scalar::U16), Value::new(0, Scalar::U8)],
        }),
        ExprKind::Record { fields, .. } => {
            let mut out = Vec::new();
            for f in fields {
                out.extend(fold_leaves_at(p, f, refs, depth, env)?);
            }
            Some(out)
        }
        ExprKind::Vector { x, y } => Some(vec![fold(x)?, fold(y)?]),
        ExprKind::Array(items) if array_of(&e.ty).is_some() => items.iter().map(fold).collect(),
        ExprKind::Array(items) if is_array(&e.ty) => {
            let mut out = Vec::new();
            for i in items {
                out.extend(fold_leaves_at(p, i, refs, depth, env)?);
            }
            Some(out)
        }
        ExprKind::Default(d) => fold_leaves_at(p, default_of(p, d)?, refs, depth, &[]),
        ExprKind::ArrayRule { .. } => crate::array_rules::fold_rule(p, e, refs, depth, env),
        ExprKind::Text(_) | ExprKind::Template(_) if e.ty == ast::Type::Text => {
            crate::text_statics::fold_text(p, e)
        }
        ExprKind::Variant { variant, payload } if crate::unions::is_union(&e.ty) => {
            let mut fields = Vec::new();
            for f in payload {
                fields.push(fold_leaves_at(p, f, refs, depth, env)?);
            }
            crate::unions::folded(p, &e.ty, variant.index(), &fields, refs)
        }
        ExprKind::Name(Name::Global(g)) if is_composite(&e.ty) || is_array(&e.ty) => {
            let d = &p.globals[g.index()];
            if d.mutability == ast::Mutability::Var {
                return None;
            }
            fold_leaves_at(p, d.value.as_ref()?, refs, depth, &[])
        }
        _ if is_composite(&e.ty) || is_array(&e.ty) => None,
        _ => fold(e).map(|v| vec![v]),
    }
}
