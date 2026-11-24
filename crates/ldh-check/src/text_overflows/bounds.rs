//! The glyph bound of an expression: a literal's glyphs, a template's
//! literal glyphs plus each hole's bound, and the longest of what a slot
//! can hold (flows.rs), as the solver (solve.rs) has it so far.
//!
//! While a strongly connected set of slots is solved, its own slots stand
//! for themselves, so a bound is a few alternatives, each a length plus
//! some of those slots: [`Abs`] keeps, for none, one, and two or more of
//! them, the longest length that comes with that many.

use ldh_ir::ast::{self, Callee, Expr, ExprKind, RingOp, TemplatePart, Type, Wait};
use ldh_tables::Scalar;

use super::slots::{Ctx, Slot, holder, name_slot, place_slots};

/// A length with no bound: a text that feeds on itself.
pub(super) const UNBOUNDED: u32 = u32::MAX;

/// How deep an expression is followed: past the elaborator's own limit
/// (expr.rs ▸ MAX_EXPR_DEPTH, a conversion or two a level), so only a
/// refused program's tree is cut.
const DEPTH: usize = 4 * crate::expr::MAX_EXPR_DEPTH;

/// A bound as alternatives: `at[k]` is the longest length among those
/// that also hold k of the slots being solved (2 for two or more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Abs {
    pub at: [Option<u32>; 3],
}

impl Abs {
    pub const ZERO: Abs = Abs::known(0);

    pub const fn known(n: u32) -> Abs {
        Abs {
            at: [Some(n), None, None],
        }
    }

    /// A slot being solved, standing for itself.
    pub const fn own() -> Abs {
        Abs {
            at: [None, Some(0), None],
        }
    }

    /// The length where no slot being solved is in it: the bound once
    /// every slot is known.
    pub fn length(self) -> u32 {
        self.at[0].unwrap_or(0)
    }

    /// Both, one after the other, as a template's pieces.
    pub fn plus(self, other: Abs) -> Abs {
        let mut out = Abs { at: [None; 3] };
        for (i, a) in self.at.iter().enumerate() {
            for (j, b) in other.at.iter().enumerate() {
                if let (Some(a), Some(b)) = (a, b) {
                    let k = (i + j).min(2);
                    out.at[k] = out.at[k].max(Some(a.saturating_add(*b)));
                }
            }
        }
        out
    }

    /// Either, as an `if`'s two values.
    pub fn or(self, other: Abs) -> Abs {
        let mut out = self;
        for (o, b) in out.at.iter_mut().zip(other.at) {
            *o = (*o).max(b);
        }
        out
    }
}

/// How a slot's bound is looked up while an expression is bounded.
pub(super) type Look<'a> = dyn FnMut(Slot) -> Abs + 'a;

/// The bound of `e` where `ctx` stands: the longest text anywhere in its
/// value.
pub(super) fn bound(p: &ast::Program, e: &Expr, ctx: Ctx, look: &mut Look<'_>) -> Abs {
    walk(p, e, ctx, look, DEPTH)
}

fn walk(p: &ast::Program, e: &Expr, ctx: Ctx, look: &mut Look<'_>, depth: usize) -> Abs {
    let Some(depth) = depth.checked_sub(1) else {
        return Abs::ZERO;
    };
    if !may_hold_text(&e.ty) {
        return Abs::ZERO;
    }
    let each = |xs: &mut dyn Iterator<Item = &Expr>, look: &mut Look<'_>| {
        xs.fold(Abs::ZERO, |acc, x| acc.or(walk(p, x, ctx, look, depth)))
    };
    match &e.kind {
        ExprKind::Text(g) => Abs::known(len(g.len())),
        ExprKind::Template(parts) => parts.iter().fold(Abs::ZERO, |acc, part| {
            acc.plus(match part {
                TemplatePart::Text(g) => Abs::known(len(g.len())),
                TemplatePart::Hole { value, format } => {
                    hole(p, value, format.as_deref(), ctx, look, depth)
                }
            })
        }),
        ExprKind::Name(n) => name_slot(n, ctx).map_or(Abs::ZERO, &mut *look),
        ExprKind::Field { base, field } | ExprKind::OptField { base, field } => {
            holder(p, &base.ty).map_or(Abs::ZERO, |h| look(Slot::Field(h, *field)))
        }
        ExprKind::Index { base, .. } => walk(p, base, ctx, look, depth),
        ExprKind::Convert { value, .. } => walk(p, value, ctx, look, depth),
        ExprKind::If {
            then, otherwise, ..
        } => each(&mut [&**then, &**otherwise].into_iter(), look),
        ExprKind::Coalesce { value, default } => {
            each(&mut [&**value, &**default].into_iter(), look)
        }
        ExprKind::Record { fields: xs, .. }
        | ExprKind::Variant { payload: xs, .. }
        | ExprKind::Array(xs) => each(&mut xs.iter(), look),
        ExprKind::ArrayRule { element, .. } => walk(p, element, ctx, look, depth),
        ExprKind::Call(c) | ExprKind::ChainCall(c) => call(p, c, ctx, look),
        ExprKind::Await(w) => match &**w {
            Wait::Task(c) => call(p, c, ctx, look),
            _ => Abs::ZERO,
        },
        ExprKind::Default(d) => look(Slot::Default(*d)),
        _ => Abs::ZERO,
    }
}

/// What a call gives: its callee's result, or the ring's element a `pop`
/// or `top` reads.
fn call(p: &ast::Program, c: &ast::Call, ctx: Ctx, look: &mut Look<'_>) -> Abs {
    match c.callee {
        Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => look(Slot::Result(id)),
        Callee::Ring(RingOp::Pop | RingOp::Top) => match c.args.first() {
            Some(ast::Arg::Inout(place)) => {
                place_slots(p, place, ctx).map_or(Abs::ZERO, |(read, _)| look(read))
            }
            _ => Abs::ZERO,
        },
        _ => Abs::ZERO,
    }
}

/// A hole's bound: a text's, or the most glyphs a value of its type shows
/// by its format.
fn hole(
    p: &ast::Program,
    value: &Expr,
    format: Option<&str>,
    ctx: Ctx,
    look: &mut Look<'_>,
    depth: usize,
) -> Abs {
    if value.ty == Type::Text {
        walk(p, value, ctx, look, depth)
    } else {
        Abs::known(hole_width(p, &value.ty, format))
    }
}

/// The most glyphs a hole of type `ty` shows with `format` (03 ▸ Templates
/// ▸ Formats; ldh-interp text_format.rs): an integer's widest decimal, its
/// sign included (`-128`), one more for `+` on an unsigned type; a
/// fixed-point value's widest shortest decimal (`-127.996`), or with `.N`
/// its whole part, sign and point and N places (`-128.00`); a `bool`'s
/// `false`; an enum's or a row's longest name; a width wider than these is
/// the width. A width the ROM cannot build is no width (`holes.rs ▸ MOST`),
/// so the template's bound is its other parts' and D-HOLE-FORMAT has that
/// fault alone (review rv225 F3). A type no hole shows yet shows nothing.
pub(super) fn hole_width(p: &ast::Program, ty: &Type, format: Option<&str>) -> u32 {
    let width = format
        .filter(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|f| f.parse::<u32>().ok())
        .filter(|w| *w <= crate::holes::MOST)
        .unwrap_or(0);
    let plus = format == Some("+");
    let places = format
        .and_then(|f| f.strip_prefix('.'))
        .and_then(|n| n.parse::<u32>().ok());
    let widest = match ty {
        Type::Scalar(s) => scalar_width(*s, plus, places),
        Type::Index(_, w) | Type::Row(_, w) if format.is_some() => {
            scalar_width(w.scalar(), plus, places)
        }
        Type::Index(_, w) => scalar_width(w.scalar(), false, None),
        Type::Row(t, _) => p.tables.get(t.index()).map_or(0, |t| {
            longest(t.rows.iter().filter_map(|r| r.name.as_deref()))
        }),
        Type::Enum(id) => p
            .enums
            .get(id.index())
            .map_or(0, |e| longest(e.members.iter().map(String::as_str))),
        // `right`, the longest of a `Dir`'s names.
        Type::Dir => 5,
        _ => 0,
    };
    widest.max(width)
}

fn scalar_width(s: Scalar, plus: bool, places: Option<u32>) -> u32 {
    let (digits, signed) = match s {
        Scalar::Bool => return 5,
        Scalar::U8 => (3, false),
        Scalar::I8 => (3, true),
        Scalar::U16 => (5, false),
        Scalar::I16 => (5, true),
        Scalar::U32 => (10, false),
        Scalar::I32 => (10, true),
        // A fixed-point value's whole part: `-128` and `-32768` once
        // rounded, `-127.996` and `-32767.996` as the shortest decimal.
        Scalar::Fx => {
            return places.map_or(8, |n| 4 + if n > 0 { 1 + n } else { 0 });
        }
        Scalar::Px => {
            return places.map_or(10, |n| 6 + if n > 0 { 1 + n } else { 0 });
        }
    };
    digits + u32::from(signed || plus)
}

fn longest<'a>(names: impl Iterator<Item = &'a str>) -> u32 {
    names.map(|n| len(n.chars().count())).max().unwrap_or(0)
}

fn len(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(UNBOUNDED)
}

/// Whether a value of type `ty` can hold a text anywhere a slot sees it:
/// a reference's or a row's texts are its fields', read through them.
fn may_hold_text(ty: &Type) -> bool {
    match ty {
        Type::Text | Type::Record(_) | Type::Union(_) => true,
        Type::Optional(t) | Type::Array(t, _) | Type::Ring(t, _) => may_hold_text(t),
        _ => false,
    }
}
