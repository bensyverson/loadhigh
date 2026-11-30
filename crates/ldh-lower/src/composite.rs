//! Records and vectors as their scalar leaves: a `v2` is two `px`, a
//! `vel2` two `fx`, a record its fields' leaves in declaration order, each
//! placed after the last (patterns.md §8's field rule; the frozen platformer
//! layout's `vel` and `body`). Every row the lowering emits for one moves a
//! leaf at a time: M1's copy, the Store rows, and C14's n-byte compare
//! (Errata 11).

use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;

use ldh_ir::ast::{self, ExprKind, Name, Type};
use ldh_tables::{Scalar, Value};

use crate::fold::{Binders, fold_in};
use crate::refs::RefForm;

thread_local! {
    /// The records and unions a `saved` var's type reaches (question 996
    /// (a)): the text leaves under them are wide — a descriptor, a count
    /// and 128 glyph numbers, 131 bytes — so a restored text fits whatever
    /// place holds one. Set once per lowering (lib.rs ▸ [`crate::lower`]).
    static WIDE: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
}

/// Marks every type a `saved` var of `p` reaches that holds text, so
/// every place of such a type lays its text leaves out the same wide way.
pub(crate) fn set_wide(p: &ast::Program) {
    let mut wide = HashSet::new();
    for g in saved_vars(p) {
        mark(p, &g.ty, &mut wide);
    }
    WIDE.with(|w| *w.borrow_mut() = wide);
}

/// The program's `saved` vars, in the typed AST's declaration order.
fn saved_vars(p: &ast::Program) -> impl Iterator<Item = &ast::GlobalDecl> {
    (p.globals.iter()).filter(|g| g.saved && g.mutability == ast::Mutability::Var)
}

/// Marks `t` and every type it holds when a text is under it.
fn mark(p: &ast::Program, t: &Type, wide: &mut HashSet<u32>) {
    match t {
        Type::Record(id) => {
            if wide.insert(id.0) {
                for f in &p.records[id.index()].fields {
                    mark(p, &f.ty, wide);
                }
            }
        }
        Type::Union(id) => {
            if wide.insert(id.0) {
                for v in &p.unions[id.index()].variants {
                    for f in &v.fields {
                        mark(p, &f.ty, wide);
                    }
                }
            }
        }
        Type::Array(elem, _) => mark(p, elem, wide),
        _ => {}
    }
}

/// Whether a text leaf of `t`, or under it, is wide: `t` is a record or
/// union a saved var's type reaches.
pub(crate) fn is_wide(t: &Type) -> bool {
    let id = match t {
        Type::Record(id) => id.0,
        Type::Union(id) => id.0,
        _ => return false,
    };
    WIDE.with(|w| w.borrow().contains(&id))
}

/// Whether any type is marked: a program whose saved set holds text under
/// a record or union, which then builds wide text values (text_store.rs).
pub(crate) fn any_wide() -> bool {
    WIDE.with(|w| !w.borrow().is_empty())
}

/// Whether a value of type `t` holds a text anywhere.
pub(crate) fn holds_text(p: &ast::Program, t: &Type) -> bool {
    match t {
        Type::Text => true,
        Type::Record(id) => p
            .records
            .get(id.index())
            .is_some_and(|d| d.fields.iter().any(|f| holds_text(p, &f.ty))),
        Type::Union(id) => p.unions.get(id.index()).is_some_and(|d| {
            d.variants
                .iter()
                .any(|v| v.fields.iter().any(|f| holds_text(p, &f.ty)))
        }),
        Type::Array(elem, _) => holds_text(p, elem),
        _ => false,
    }
}

/// Whether any `saved` var's type holds text anywhere, so the save code
/// reads a stored value through its descriptor (question 996 (a)).
pub(crate) fn saved_holds_text(p: &ast::Program) -> bool {
    saved_vars(p).any(|g| holds_text(p, &g.ty))
}

/// The refusal of a value whose leaves hold a wide text's run copied into a
/// place laid out narrower: the run cannot fit, and cutting it to its
/// descriptor would show garbage or an empty text (review rv226 F9; its
/// reach is the value's leaves, so a record built with a wide text's value
/// is refused too: review rv230 F1). The wording is the one a record
/// field's store has always given (`n.name = saved_name`).
pub(crate) const NARROW_TEXT: &str =
    "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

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
    leaves_at(p, t, refs, false)
}

/// [`leaves`] for a `saved` var's own place, its text leaves wide too
/// whatever its type names, so a restored text fits it (question 996
/// (a)); a record or union's are wide already where a saved var's type
/// reaches them ([`is_wide`]).
pub(crate) fn leaves_saved(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Option<Vec<Leaf>> {
    leaves_at(p, t, refs, true)
}

/// The leaves of a value of type `t`, its text leaves wide where `wide`
/// says at the top (a record's or union's own marking decides below it).
fn leaves_at(p: &ast::Program, t: &ast::Type, refs: RefForm, wide: bool) -> Option<Vec<Leaf>> {
    let mut out = Vec::new();
    let mut at = 0;
    push(p, t, "", refs, wide, &mut at, &mut out)?;
    Some(out)
}

fn push(
    p: &ast::Program,
    t: &ast::Type,
    path: &str,
    refs: RefForm,
    wide: bool,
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
        // text). Wide, its copies are a count and 128 glyph numbers —
        // the glyphs descriptor's run, which a restored text fills
        // (question 996 (a)).
        ast::Type::Text => {
            leaf(Scalar::U16, path.to_owned(), at, false);
            let copies = if wide {
                1 + usize::from(ldh_ir::lir::GLYPH_COPY)
            } else {
                usize::from(crate::text_store::copy_bytes())
            };
            for i in 0..copies {
                leaf(Scalar::U8, format!("{path}.#t{i}"), at, false);
            }
        }
        // A map value is an asset, which the trace leaves out (ldh-interp
        // value.rs ▸ Storage::Asset; trace.rs ▸ flatten); so is a picture's
        // handle (blits.rs), and a canvas's (canvases.rs).
        ast::Type::Map(_)
        | ast::Type::Asset(
            ast::AssetKind::Map | ast::AssetKind::Picture | ast::AssetKind::Canvas,
        ) => leaf(Scalar::U8, path.to_owned(), at, false),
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
        // A record's fields: under a marked record (or a saved var's own
        // walk) its text leaves are wide, so every place of the type lays
        // them out alike.
        ast::Type::Record(r) => {
            let wide = wide || is_wide(t);
            for f in &p.records[r.index()].fields {
                push(p, &f.ty, &format!("{path}.{}", f.name), refs, wide, at, out)?;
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
            push(p, elem, "", refs, wide, &mut size, &mut one)?;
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
            push(p, elem, "", refs, wide, &mut size, &mut one)?;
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

/// A `saved` var's WRAM image in segments (ldh-ir `lir::VarSeg`): its raw
/// byte runs, and its wide text leaves — a descriptor leaf followed by
/// 129 copy bytes of its own path, told by their `#t` names — whose
/// record is their glyphs' codes (question 996 (a)). Read off the leaves
/// themselves, so it cannot drift from their layout. No text leaf leaves
/// the segments empty: the var's record value is its WRAM image whole.
pub(crate) fn save_segs(leaves: &[Leaf]) -> Vec<ldh_ir::lir::VarSeg> {
    fn text_at(leaves: &[Leaf], i: usize) -> bool {
        leaves.get(i).is_some_and(|l| l.ty == Scalar::U16)
            && leaves.get(i + 129).is_some_and(|l| l.ty == Scalar::U8)
            && (1..=129).all(|k| {
                leaves.get(i + k).is_some_and(|l| {
                    l.ty == Scalar::U8 && l.path == format!("{}.#t{}", leaves[i].path, k - 1)
                })
            })
    }
    if !(0..leaves.len()).any(|i| text_at(leaves, i)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < leaves.len() {
        if text_at(leaves, i) {
            out.push(ldh_ir::lir::VarSeg::Text { off: leaves[i].rel });
            i += 130;
            continue;
        }
        // A raw run: the bytes up to the next text leaf.
        let start = leaves[i].rel;
        let mut end = start;
        while i < leaves.len() && !text_at(leaves, i) {
            end = leaves[i].rel + leaves[i].ty.bytes() as u16;
            i += 1;
        }
        out.push(ldh_ir::lir::VarSeg::Raw {
            off: start,
            len: end - start,
        });
    }
    out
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
                // A record a saved var's type reaches lays its text leaves
                // out wide: the fields after one start past the run, not
                // after its narrow head (review rv226 F9).
                let wide = is_wide(&ty);
                let mut at = at;
                for f in &p.records[r.index()].fields {
                    children.push(Item {
                        ty: f.ty.clone(),
                        path: format!("{path}.{}", f.name),
                        at,
                        when: when.clone(),
                        levels: levels + 1,
                    });
                    let field = if wide {
                        leaves_saved(p, &f.ty, refs)
                    } else {
                        leaves(p, &f.ty, refs)
                    };
                    at += field.map_or(0, |l| size(&l));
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
            // A record a saved var's type reaches lays its text leaves
            // out wide, so a text field's range (and every field after
            // it) follows the wide layout (review rv226 F9: a narrow
            // range here read the next field's bytes as copies).
            let wide = is_wide(t);
            let mut start = 0;
            for (i, fd) in fields.iter().enumerate() {
                let n = if wide {
                    leaves_saved(p, &fd.ty, refs)?
                } else {
                    leaves(p, &fd.ty, refs)?
                }
                .len();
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
/// A text leaf starts at the width its place holds it with (wide under a
/// type a saved var's type reaches, question 996 (a)); a saved var of
/// text alone falls to its slot's zeros where the narrow walk cannot
/// match it (statics.rs ▸ `starts`).
pub(crate) fn start_leaves(p: &ast::Program, t: &ast::Type, refs: RefForm) -> Option<Vec<Value>> {
    start_at(p, t, refs, false, 16)
}

fn start_at(
    p: &ast::Program,
    t: &ast::Type,
    refs: RefForm,
    wide: bool,
    depth: u8,
) -> Option<Vec<Value>> {
    let depth = depth.checked_sub(1)?;
    // A record or union a saved var's type reaches lays its text leaves
    // wide, so their start matches the slot (question 996 (a)).
    let wide = match t {
        ast::Type::Record(_) | ast::Type::Union(_) => wide || is_wide(t),
        _ => wide,
    };
    let field = |ty: &ast::Type, default: Option<&ast::Expr>| match default {
        // A text default folds at the narrow width even under a place
        // that holds text wide (a saved record's text field): its copies
        // are the run's zeros, so the wide slot's start image is padded
        // to the width the place holds (review rv226 F6).
        Some(d) => {
            let mut leaves = fold_leaves_in(p, d, refs)?;
            if wide && *ty == ast::Type::Text {
                let want = leaves_at(p, ty, refs, true)?.len();
                if leaves.len() > want {
                    return None;
                }
                leaves.resize(want, Value::new(0, Scalar::U8));
            }
            Some(leaves)
        }
        None => start_at(p, ty, refs, wide, depth),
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
            let one = start_at(p, elem, refs, wide, depth)?;
            Some(
                one.iter()
                    .cycle()
                    .take(one.len() * *n as usize)
                    .cloned()
                    .collect(),
            )
        }
        _ => Some(
            leaves_at(p, t, refs, wide)?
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
        // In the checked form a reference is two leaves, which the scalar
        // fold below would give one of.
        ExprKind::Array(items)
            if array_of(&e.ty).is_some()
                && !(refs == RefForm::Checked
                    && matches!(&e.ty, Type::Array(t, _) if crate::refs::is_ref(t))) =>
        {
            items.iter().map(fold).collect()
        }
        ExprKind::Array(items) if is_array(&e.ty) => {
            let mut out = Vec::new();
            for i in items {
                out.extend(fold_leaves_at(p, i, refs, depth, env)?);
            }
            Some(out)
        }
        ExprKind::Default(d) => fold_leaves_at(p, default_of(p, d)?, refs, depth, &[]),
        // A constant condition's side, as fold.rs folds a scalar's.
        ExprKind::If {
            cond,
            then,
            otherwise,
        } if is_composite(&e.ty) || is_array(&e.ty) => {
            let side = if fold(cond)?.raw() != 0 {
                then
            } else {
                otherwise
            };
            fold_leaves_at(p, side, refs, depth, env)
        }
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
