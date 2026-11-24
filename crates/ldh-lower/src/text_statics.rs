//! Stored texts a start value, a declaration's default or a table's cell
//! holds (text_store.rs; patterns.md Errata 212 and 240): numbered before
//! any code is lowered, so a start value folds to its descriptor's
//! number, and their descriptors, whose holes are a `var` read when shown
//! or a constant drawn into a literal.

use ldh_ir::ast::{self, ExprKind, Glyph, Name, Origin, TemplatePart};
use ldh_ir::lir::{DescPiece, FixedShow};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::text::Literals;
use crate::text_elems::elem_piece;
use crate::text_store::{Shape, copy_bytes, read_piece, shape_of};

/// The text expressions a start value or a declaration's default holds,
/// each numbered by its place here (from 1): their descriptors come
/// first, so folding a start value knows its number before any code is
/// lowered.
pub(crate) fn static_texts<'p>(p: &'p ast::Program) -> Vec<&'p ast::Expr> {
    let mut out = Vec::new();
    let mut add = |e: &'p ast::Expr| collect(e, &mut out, 16);
    for g in &p.globals {
        if let Some(v) = &g.value {
            add(v);
        }
    }
    for r in &p.records {
        for f in &r.fields {
            if let Some(d) = &f.default {
                add(d);
            }
        }
    }
    for u in &p.unions {
        for v in &u.variants {
            for f in &v.fields {
                if let Some(d) = &f.default {
                    add(d);
                }
            }
        }
    }
    // A table's cells, which its rows in ROM hold (table_rows.rs).
    for t in &p.tables {
        for r in &t.rows {
            r.cells.iter().for_each(&mut add);
        }
    }
    out
}

fn collect<'p>(e: &'p ast::Expr, out: &mut Vec<&'p ast::Expr>, depth: u8) {
    let Some(depth) = depth.checked_sub(1) else {
        return;
    };
    match &e.kind {
        ExprKind::Text(_) | ExprKind::Template(_) if e.ty == ast::Type::Text => out.push(e),
        ExprKind::Record { fields, .. } => fields.iter().for_each(|f| collect(f, out, depth)),
        ExprKind::Array(items) => items.iter().for_each(|i| collect(i, out, depth)),
        ExprKind::Variant { payload, .. } => payload.iter().for_each(|f| collect(f, out, depth)),
        _ => {}
    }
}

/// A start value's text `e` as its leaves' values: its number among
/// [`static_texts`], no copies. None for a text that is not one.
pub(crate) fn fold_text(p: &ast::Program, e: &ast::Expr) -> Option<Vec<ldh_tables::Value>> {
    let n = static_texts(p).iter().position(|s| std::ptr::eq(*s, e))?;
    // Past the glyphs descriptor, when the program's saved set holds text
    // (question 996 (a)): a bare `saved` text holds it as its own wide
    // leaf, so `saved_holds_text`, not `any_wide` (review rv226 F1).
    let n = n + 1 + usize::from(crate::composite::saved_holds_text(p));
    let mut out = vec![ldh_tables::Value::new(n as i64, Scalar::U16)];
    out.extend((0..copy_bytes()).map(|_| ldh_tables::Value::new(0, Scalar::U8)));
    Some(out)
}

/// Each of [`static_texts`]'s descriptors, numbered 1 on, before any
/// code is lowered: a start value has no locals to copy, so its holes are
/// a `var` read when shown or a constant drawn into a literal now.
pub(crate) fn register_statics(
    m: &crate::model::Model<'_>,
    statics: &crate::statics::Statics,
    lits: &mut Literals,
) -> Result<(), LowerError> {
    // The glyphs descriptor, first when the program's saved set holds text
    // (question 996 (a)): a wide text place holds its number when a
    // restored run sits there, and its copies hold the run. Number 1;
    // ldh-gb's save code writes it (saves.rs ▸ SAV_TEXT_DESC). A `saved`
    // text alone is such a place, so the predicate is `saved_holds_text`,
    // not `any_wide` (review rv226 F1). Its run is what a `restore` wrote,
    // which no compile-time wrap knows, so a `say` of a stored text wraps
    // at the `await` (leaf `KzKKxz`), as with a stored template's holes.
    if crate::composite::saved_holds_text(m.p) {
        let glyphs = vec![DescPiece::CopyGlyphs { offset: 0 }];
        crate::text_store::note_holes(&glyphs);
        lits.descs.push(glyphs);
    }
    for e in static_texts(m.p) {
        let o = &e.origin;
        let refuse = |what: &str| LowerError::Unsupported {
            what: what.to_owned(),
            at: m.at(o),
        };
        let chars = |g: &ast::Glyphs| -> Result<Vec<char>, LowerError> {
            g.0.iter()
                .map(|g| match g {
                    Glyph::Char(c) => Ok(*c),
                    Glyph::Named(_) => Err(refuse("a named glyph (`\\g{…}`)")),
                })
                .collect()
        };
        let mut desc = Vec::new();
        match &e.kind {
            ExprKind::Text(g) => {
                let c = chars(g)?;
                if !c.is_empty() {
                    desc.push(DescPiece::Lit(lits.index(*o, 0, c)));
                }
            }
            ExprKind::Template(parts) => {
                for (i, part) in parts.iter().enumerate() {
                    match part {
                        TemplatePart::Text(g) => {
                            let c = chars(g)?;
                            if !c.is_empty() {
                                desc.push(DescPiece::Lit(lits.index(*o, i, c)));
                            }
                        }
                        TemplatePart::Hole { value, format } => {
                            desc.push(static_hole(m, statics, lits, value, format, *o, i)?);
                        }
                    }
                }
            }
            _ => return Err(LowerError::Internal("a static text of no text".into())),
        }
        desc.retain(|d| !matches!(d, DescPiece::Lit(l) if lits.pieces[*l].is_empty()));
        crate::text_store::note_holes(&desc);
        lits.descs.push(desc);
        lits.desc_at.insert(*o, lits.descs.len());
    }
    Ok(())
}

/// A start value's hole: a constant drawn into a literal, else a `var`.
fn static_hole(
    m: &crate::model::Model<'_>,
    statics: &crate::statics::Statics,
    lits: &mut Literals,
    value: &ast::Expr,
    format: &Option<String>,
    o: Origin,
    part: usize,
) -> Result<DescPiece, LowerError> {
    let refuse = |what: &str| LowerError::Unsupported {
        what: what.to_owned(),
        at: m.at(&o),
    };
    let shape = shape_of(m.p, lits, value, format.as_deref()).map_err(|w| refuse(&w))?;
    if let Some(v) = crate::fold::fold(m.p, value) {
        let shown: Vec<char> = match &shape {
            Shape::U8 => v.raw().to_string().chars().collect(),
            Shape::U16 { width } => format!("{:>w$}", v.raw(), w = usize::from(*width))
                .chars()
                .collect(),
            Shape::Name(names) => usize::try_from(v.raw())
                .ok()
                .and_then(|k| names.get(k))
                .map(|&n| lits.pieces[n].clone())
                .ok_or_else(|| refuse("a constant hole past its names"))?,
            Shape::Fixed { show, .. } => fixed_shown(v.raw(), *show).chars().collect(),
            Shape::Int { show, .. } => int_shown(v.raw(), *show).chars().collect(),
            Shape::Text => return Err(refuse("a top-level template's text hole of a constant")),
        };
        return Ok(DescPiece::Lit(lits.index(o, part, shown)));
    }
    if let Some(address) = place_address(m, statics, None, value) {
        return Ok(read_piece(shape, address));
    }
    // An element of a base at an index read when shown (text_elems.rs).
    match crate::text_elems::elem_place(m, statics, None, value, false) {
        Ok(Some(place)) => Ok(elem_piece(&place, shape, 0)),
        Ok(None) => Err(refuse(
            "a top-level template's hole other than a `var`, a field or element of one, or a constant",
        )),
        Err(w) => Err(refuse(&w)),
    }
}

/// What an integer hole of value `n` shows by `show`, for a constant drawn
/// into a literal: the interpreter's text_format.rs ▸ number.
fn int_shown(n: i64, show: FixedShow) -> String {
    let bare = n.to_string();
    match show {
        FixedShow::Width(w) => format!("{bare:>w$}", w = usize::from(w)),
        FixedShow::Zero(w) => {
            let (sign, body) = bare.split_at(usize::from(n < 0));
            let zeros = usize::from(w).saturating_sub(bare.len());
            format!("{sign}{}{body}", "0".repeat(zeros))
        }
        FixedShow::Plus if n >= 0 => format!("+{bare}"),
        _ => bare,
    }
}

/// What a fixed-point hole of raw `raw` shows by `show`, for a constant
/// drawn into a literal: the interpreter's text_format.rs ▸ number, on
/// ldh-tables decimal.rs's decimals.
fn fixed_shown(raw: i64, show: FixedShow) -> String {
    let bare = ldh_tables::fixed_shortest(raw);
    match show {
        FixedShow::Bare => bare,
        FixedShow::Places(n) => ldh_tables::fixed_places(raw, u32::from(n)),
        FixedShow::Width(w) => format!("{bare:>w$}", w = usize::from(w)),
        FixedShow::Zero(w) => {
            let (sign, body) = bare.split_at(usize::from(bare.starts_with('-')));
            let zeros = usize::from(w).saturating_sub(bare.len());
            format!("{sign}{}{body}", "0".repeat(zeros))
        }
        FixedShow::Plus if bare.starts_with('-') => bare,
        FixedShow::Plus => format!("+{bare}"),
    }
}

/// The fixed address of the place `e` reads: a `var`, a scene's field (the
/// running scene's own when `scene` is its index), or a field or a
/// constant element of one; None for any other.
pub(crate) fn place_address(
    m: &crate::model::Model<'_>,
    statics: &crate::statics::Statics,
    scene: Option<usize>,
    e: &ast::Expr,
) -> Option<u16> {
    match &e.kind {
        ExprKind::Name(Name::Global(g)) => statics.vars.get(&g.0).map(|s| s.offset),
        ExprKind::Name(Name::SceneField(s, f)) => {
            let slot = &statics.scene_fields[m.scene_ix(*s)][f.index()];
            Some(statics.union_start + slot.offset)
        }
        ExprKind::Name(Name::OwnerField(f)) => {
            let slot = &statics.scene_fields[scene?][f.index()];
            Some(statics.union_start + slot.offset)
        }
        ExprKind::Field { base, field } if crate::composite::is_composite(&base.ty) => {
            let start = place_address(m, statics, scene, base)?;
            let all = crate::composite::leaves(m.p, &base.ty, m.refs)?;
            let r = crate::composite::field_range(m.p, &base.ty, *field, m.refs)?;
            all.get(r.start).map(|l| start + l.rel)
        }
        ExprKind::Index { base, index } => {
            let ast::Type::Array(elem, n) = &base.ty else {
                return None;
            };
            let i = u32::try_from(crate::fold::fold(m.p, index)?.raw()).ok()?;
            if i >= *n {
                return None;
            }
            let start = place_address(m, statics, scene, base)?;
            let size = crate::composite::size(&crate::composite::leaves(m.p, elem, m.refs)?);
            Some(start + size * i as u16)
        }
        _ => None,
    }
}
