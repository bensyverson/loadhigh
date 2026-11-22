//! Stored texts (04 ▸ A stored text in the interpreter; patterns.md
//! Errata 212). A `text` place holds two bytes, its descriptor's number
//! (0 the empty text), then [`copy_bytes`] bytes of copies: a template
//! stored takes the value of each hole that names a local or a parameter
//! when stored (Revision 245) and keeps every other hole as the place it
//! reads when shown, so its descriptor ([`TextDesc`], in ROM) holds the
//! literal runs, the places, and where in the copies each copied value
//! is. ldh-gb's textstore.asm shows a value through its descriptor.
//!
//! The copies' size is the program's widest template's, which the
//! lowering learns only as it lowers code: [`crate::program`] lowers once
//! with none, then again with the size the first pass asked for.

use std::cell::Cell;

use ldh_ir::ast::{self, ExprKind, Glyph, Name, Origin, TemplatePart};
use ldh_ir::lir::{DescPiece, FixedShow, Op, Operand, TextDesc, TextPiece};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::any_wide;
use crate::text::Literals;

thread_local! {
    /// The copies' bytes this lowering lays every text value out with.
    static COPY: Cell<u16> = const { Cell::new(0) };
    /// The most copy bytes a template met so far asked for.
    static NEED: Cell<u16> = const { Cell::new(0) };
    /// Whether this lowering's layout places the staging values.
    static STAGED: Cell<bool> = const { Cell::new(false) };
    /// Whether some text met so far needed a staging value.
    static WANT_STAGE: Cell<bool> = const { Cell::new(false) };
    /// Whether this lowering wraps a `say` of a stored text on the ROM.
    static WRAPPED: Cell<bool> = const { Cell::new(false) };
    /// Whether some descriptor met so far holds more than literal runs.
    static WANT_WRAP: Cell<bool> = const { Cell::new(false) };
}

/// The texts a statement may build with copies at once (a record or an
/// array of such templates): each needs its own staging value.
pub(crate) const STAGES: u16 = 4;

/// The staging values' symbol.
pub(crate) const STAGE: &str = "wTextStage";

/// The copies' bytes of every text value in the program being lowered.
pub(crate) fn copy_bytes() -> u16 {
    COPY.with(Cell::get)
}

/// A text value's bytes: its copies' where the program has no wide text
/// leaf, else the wide value's 131 (a descriptor, a count and 128 glyph
/// numbers), which a narrow value's bytes are the head of.
pub(crate) fn text_bytes() -> u16 {
    let wide = 1 + ldh_ir::lir::GLYPH_COPY;
    2 + if any_wide() {
        wide.max(copy_bytes())
    } else {
        copy_bytes()
    }
}

/// How this lowering lays text out: the copies' bytes, and whether the
/// staging values are placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Layout {
    pub copy: u16,
    pub staged: bool,
    /// Whether the program stores a text that is more than literal runs,
    /// so no compile-time wrap knows what a `say` of a stored text shows
    /// (it wraps at the `await`, question 863 (a)).
    pub wrapped: bool,
}

/// Lays text values out by `l`, from now on in this thread, and forgets
/// what the last lowering asked for.
pub(crate) fn set_layout(l: Layout) {
    COPY.with(|c| c.set(l.copy));
    STAGED.with(|c| c.set(l.staged));
    WRAPPED.with(|c| c.set(l.wrapped));
    NEED.with(|c| c.set(0));
    WANT_STAGE.with(|c| c.set(false));
    WANT_WRAP.with(|c| c.set(false));
}

/// The layout the lowering since [`set_layout`] asked for.
pub(crate) fn needed() -> Layout {
    Layout {
        copy: NEED.with(Cell::get),
        staged: WANT_STAGE.with(Cell::get),
        wrapped: WANT_WRAP.with(Cell::get),
    }
}

/// Whether a `say` of a stored text wraps on the ROM, not at compile time.
pub(crate) fn wrapped() -> bool {
    WRAPPED.with(Cell::get)
}

/// A descriptor of more than literal runs was met: the next pass wraps a
/// `say` of a stored text at the `await`.
pub(crate) fn note_holes(desc: &TextDesc) {
    if desc.iter().any(|d| !matches!(d, DescPiece::Lit(_))) {
        WANT_WRAP.with(|c| c.set(true));
    }
}

/// Whether the staging values are placed (statics.rs).
pub(crate) fn staged() -> bool {
    STAGED.with(Cell::get)
}

fn need(n: u16) {
    NEED.with(|c| c.set(c.get().max(n)));
}

/// How a hole shows, from its type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    U8,
    U16 {
        width: u8,
    },
    /// A byte's name: literal `names[v]`.
    Name(Vec<usize>),
    Text,
    /// A fixed-point value of `bytes` bytes (2 an `fx`, 3 a `px`).
    Fixed {
        bytes: u8,
        show: FixedShow,
    },
    /// An integer shown by a format a `U8` or a `U16` does not take, or
    /// of a type they are not (a `u32`, a signed one).
    Int {
        ty: Scalar,
        show: FixedShow,
    },
}

impl Shape {
    /// The bytes a copy of such a value takes.
    fn bytes(&self) -> u16 {
        match self {
            Shape::U16 { .. } => 2,
            Shape::Fixed { bytes, .. } => u16::from(*bytes),
            Shape::Int { ty, .. } => ty.bytes() as u16,
            // A count, then the glyphs.
            Shape::Text => 1 + ldh_ir::lir::GLYPH_COPY,
            _ => 1,
        }
    }

    /// The type a copy of such a value is stored as.
    fn scalar(&self) -> Scalar {
        match self {
            Shape::U16 { .. } => Scalar::U16,
            Shape::Fixed { bytes: 2, .. } => Scalar::Fx,
            Shape::Fixed { .. } => Scalar::Px,
            Shape::Int { ty, .. } => *ty,
            _ => Scalar::U8,
        }
    }
}

/// How a fixed-point hole's format shows it (03 ▸ Templates ▸ Formats;
/// question 789): none, `+`, `.N`, `0W` or `W`; None for another (the
/// checker refuses it, D-HOLE-FORMAT).
/// How an integer hole's format shows it: [`fixed_show`]'s but `.N`.
fn int_show(format: Option<&str>) -> Option<FixedShow> {
    fixed_show(format).filter(|s| !matches!(s, FixedShow::Places(_)))
}

fn fixed_show(format: Option<&str>) -> Option<FixedShow> {
    let digits = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u8>().ok())
            .flatten()
    };
    Some(match format {
        None => FixedShow::Bare,
        Some("+") => FixedShow::Plus,
        Some(f) => match (f.strip_prefix('.'), f.strip_prefix('0')) {
            (Some(n), _) => {
                FixedShow::Places(digits(n).filter(|&n| u32::from(n) <= ldh_tables::MAX_DECIMALS)?)
            }
            (None, Some(w)) if !w.is_empty() => FixedShow::Zero(digits(w)?),
            _ => FixedShow::Width(digits(f)?),
        },
    })
}

/// The literal runs and the holes the elaborator's text expression `e`
/// has: a literal is one run.
fn parts_of(e: &ast::Expr) -> Option<Vec<(usize, &TemplatePart)>> {
    match &e.kind {
        ExprKind::Template(parts) => Some(parts.iter().enumerate().collect()),
        _ => None,
    }
}

/// When a stored template's hole is read (04 ▸ A stored text, Revisions
/// 245 and 302; question 602 (b); ldh-interp text_store.rs ▸
/// find_source, which this follows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// Its value is taken when stored: a local or a parameter, a field of
    /// one, an element of one at an index known then, or any other
    /// expression (a sum, a call, a constant), computed then.
    Now,
    /// It is a place read when shown: a `var`, a scene's field, or a field
    /// or element of one at an index known when stored.
    Live,
    /// A place read when shown at an index a local gives (only the index
    /// copied), or a local at an index read when shown (the whole local
    /// copied): neither built.
    Mixed,
}

/// When hole `e` is read.
fn held(p: &ast::Program, e: &ast::Expr) -> Held {
    match &e.kind {
        ExprKind::Name(Name::Local(_) | Name::Param(_)) => Held::Now,
        ExprKind::Name(Name::Global(g))
            if p.globals[g.index()].mutability == ast::Mutability::Let =>
        {
            Held::Now
        }
        ExprKind::Name(_) => Held::Live,
        ExprKind::Convert { value, .. } => held(p, value),
        ExprKind::Field { base, .. } if crate::composite::is_composite(&base.ty) => held(p, base),
        ExprKind::Field { .. } => Held::Live,
        ExprKind::Index { base, index } => {
            let at_now = held(p, index) == Held::Now;
            let known = crate::fold::fold(p, index).is_some();
            match held(p, base) {
                Held::Now if at_now => Held::Now,
                Held::Live if at_now && known => Held::Live,
                Held::Live if !at_now => Held::Live,
                _ => Held::Mixed,
            }
        }
        _ => Held::Now,
    }
}

/// The text a top-level `let` (or a `let` record's text field) holds, which
/// the interpreter keeps whole, its template's holes read when shown
/// (ldh-interp text_store.rs ▸ find_source's `fixed`; 04 Revision 1185).
fn constant_text<'p>(p: &'p ast::Program, e: &ast::Expr) -> Option<&'p ast::Expr> {
    constant_value(p, e).filter(|v| matches!(v.kind, ExprKind::Text(_) | ExprKind::Template(_)))
}

/// The value of the `let`, or the field of a `let` record, `e` names.
fn constant_value<'p>(p: &'p ast::Program, e: &ast::Expr) -> Option<&'p ast::Expr> {
    match &e.kind {
        ExprKind::Name(Name::Global(g)) => {
            let g = &p.globals[g.index()];
            (g.mutability == ast::Mutability::Let)
                .then_some(g.value.as_ref())
                .flatten()
        }
        ExprKind::Field { base, field } => match &constant_value(p, base)?.kind {
            ExprKind::Record { fields, .. } => fields.get(field.index()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether hole `e` is read when shown, not taken when stored.
pub(crate) fn read_when_shown(p: &ast::Program, e: &ast::Expr) -> bool {
    crate::fold::fold(p, e).is_none() && held(p, e) != Held::Now
}

/// A piece reading a hole of `shape` at `address` when shown.
pub(crate) fn read_piece(shape: Shape, address: u16) -> DescPiece {
    match shape {
        Shape::U8 => DescPiece::U8 { address },
        Shape::U16 { width } => DescPiece::U16 { address, width },
        Shape::Name(names) => DescPiece::Name { address, names },
        Shape::Text => DescPiece::Text { address },
        Shape::Fixed { bytes, show } => DescPiece::Fixed {
            address,
            bytes,
            show,
        },
        Shape::Int { ty, show } => DescPiece::Int { address, ty, show },
    }
}

/// Whether `e` reads an actor's field, which a stored hole keeps live
/// through the actor (Revision 243), not built here.
fn reads_actor(e: &ast::Expr) -> bool {
    match &e.kind {
        ExprKind::Field { base, .. } => {
            crate::refs::is_ref(&base.ty)
                || matches!(base.kind, ExprKind::Name(Name::SelfActor | Name::Single(_)))
                || reads_actor(base)
        }
        ExprKind::Index { base, index } => reads_actor(base) || reads_actor(index),
        ExprKind::Binary { lhs, rhs, .. } => reads_actor(lhs) || reads_actor(rhs),
        ExprKind::Unary { operand, .. } => reads_actor(operand),
        ExprKind::Convert { value, .. } => reads_actor(value),
        _ => false,
    }
}

/// How a hole of `value`'s type shows with `format`, or what is refused.
pub(crate) fn shape_of(
    p: &ast::Program,
    lits: &mut Literals,
    value: &ast::Expr,
    format: Option<&str>,
) -> Result<Shape, String> {
    if let ast::Type::Scalar(s @ (Scalar::Fx | Scalar::Px)) = value.ty {
        let show = fixed_show(format).ok_or("a fixed-point hole's format it does not know")?;
        let bytes = if s == Scalar::Fx { 2 } else { 3 };
        return Ok(Shape::Fixed { bytes, show });
    }
    let show = int_show(format)
        .ok_or("a text hole with a format other than a width, a zero-padded width or `+`")?;
    let width = match show {
        FixedShow::Bare => None,
        FixedShow::Width(w) => Some(w),
        _ => Some(0),
    };
    let plain = matches!(show, FixedShow::Bare | FixedShow::Width(_));
    let int = |ty: Scalar| match ty {
        Scalar::U8 | Scalar::U16 if plain => None,
        _ => Some(Shape::Int { ty, show }),
    };
    let mut names = |names: Vec<String>| -> Result<Shape, String> {
        if format.is_some() {
            return Err("a format on a hole showing a name".into());
        }
        Ok(Shape::Name(
            names
                .into_iter()
                .map(|n| lits.name(n.chars().collect()))
                .collect(),
        ))
    };
    match &value.ty {
        ast::Type::Text if format.is_none() => Ok(Shape::Text),
        ast::Type::Scalar(s) if s.integer() => Ok(int(*s).unwrap_or(match (s, width) {
            (Scalar::U8, None) => Shape::U8,
            (_, w) => Shape::U16 {
                width: w.unwrap_or(0),
            },
        })),
        ast::Type::Index(_, w) => Ok(int(w.scalar()).unwrap_or(match (w.scalar(), width) {
            (Scalar::U8, None) => Shape::U8,
            (_, w) => Shape::U16 {
                width: w.unwrap_or(0),
            },
        })),
        ast::Type::Scalar(Scalar::Bool) => names(vec!["false".into(), "true".into()]),
        ast::Type::Enum(id) => names(p.enums[id.index()].members.clone()),
        ast::Type::Dir => names(["up", "down", "left", "right"].map(String::from).to_vec()),
        ast::Type::Row(t, ast::IndexWidth::U8) => {
            let rows = &p.tables[t.index()].rows;
            match rows
                .iter()
                .map(|r| r.name.clone())
                .collect::<Option<Vec<_>>>()
            {
                Some(n) => names(n),
                None => Err("a hole of a row written with no name".into()),
            }
        }
        t => {
            let ty = match t {
                ast::Type::Scalar(s) => s.name().to_owned(),
                _ => crate::naming::shape(t),
            };
            Err(format!("a text hole of type {ty}"))
        }
    }
}

impl<'a> Lower<'a> {
    /// [`shape_of`], refused at `o`.
    pub(crate) fn hole_shape(
        &mut self,
        value: &ast::Expr,
        format: Option<&str>,
        o: &Origin,
    ) -> Result<Shape, LowerError> {
        shape_of(self.m.p, self.literals, value, format).map_err(|w| self.unsupported(&w, o))
    }

    /// The text value `e` builds, as the leaves of a text place: its
    /// descriptor's number and its copies, through a staging value when
    /// it copies a hole (so a store into a place the template reads reads
    /// the old value).
    pub(crate) fn text_parts(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let (desc, copies) = self.describe(e)?;
        let id = self.literals.desc(*o, desc)?;
        let used: u16 = copies.iter().map(|(_, s, _)| s.bytes()).sum();
        need(used);
        let lv = crate::composite::leaves(self.m.p, &ast::Type::Text, self.m.refs)
            .ok_or_else(|| LowerError::Internal("text with no leaves".into()))?;
        if copies.is_empty() {
            return Ok(lv
                .iter()
                .enumerate()
                .map(|(i, l)| Operand::Imm {
                    value: if i == 0 { id as i64 } else { 0 },
                    ty: l.ty,
                })
                .collect());
        }
        let stage = self.text_stage(o)?;
        self.op(
            o,
            Op::Copy {
                dst: Operand::Abs {
                    address: stage,
                    ty: Scalar::U16,
                },
                src: Operand::Imm {
                    value: id as i64,
                    ty: Scalar::U16,
                },
            },
        );
        for (off, shape, hole) in copies {
            if shape == Shape::Text {
                let src = self.text_address(hole)?;
                self.op(
                    o,
                    Op::TextCopy {
                        dst: stage + 2 + off,
                        src,
                    },
                );
                continue;
            }
            let ty = shape.scalar();
            let dst = Operand::Abs {
                address: stage + 2 + off,
                ty,
            };
            let mut v = self.expr(hole)?;
            if v.ty() != ty {
                v = self.widen(v, ty, o)?;
            }
            self.op(o, Op::Copy { dst, src: v });
        }
        Ok(abs(stage, &lv))
    }

    /// The text value `e` builds as the leaves of a wide text place (a
    /// marked record's field, question 996 (a)): the narrow value
    /// [`Self::text_parts`] builds, its bytes copied into a wide staging
    /// value whose 129 copy bytes hold a glyph run's room. A value laid out
    /// wider than that room is refused by the copy sites' name (review
    /// rv238 F2), never cut to the room. A store of it copies the whole 131
    /// bytes, and the place's descriptor decides how it is read: the
    /// value's own, or the glyphs descriptor when a restored run sits
    /// there.
    pub(crate) fn text_parts_wide(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let narrow = self.text_parts(e)?;
        let lv = crate::composite::leaves_saved(self.m.p, &ast::Type::Text, self.m.refs)
            .ok_or_else(|| LowerError::Internal("a wide text with no leaves".into()))?;
        // A value laid out wider than the wide run — the program's widest
        // template's copies past 129, so its last copy starts inside the
        // run's 129 bytes and runs past them — cannot fit it: refuse by the
        // copy sites' name rather than cut its tail here, before any copy
        // site compares leaf counts (review rv238 F2; 05 ▸ Save/SRAM,
        // Revision 1364).
        if narrow.len() > lv.len() {
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        let stage = self.text_stage(o)?;
        let wide = abs(stage, &lv);
        for (d, s) in wide.iter().zip(&narrow) {
            if d != s {
                self.op(
                    o,
                    Op::Copy {
                        dst: d.clone(),
                        src: s.clone(),
                    },
                );
            }
        }
        Ok(wide)
    }

    /// The next staging value's address.
    fn text_stage(&mut self, o: &Origin) -> Result<u16, LowerError> {
        let k = self.literals.stage;
        if k >= STAGES {
            return Err(self.unsupported(
                "more than 4 texts with copied holes built in one statement",
                o,
            ));
        }
        self.literals.stage += 1;
        WANT_STAGE.with(|c| c.set(true));
        // The first pass, with none placed, only learns that it needs them.
        let base = self
            .statics
            .words
            .iter()
            .find(|w| w.name == STAGE)
            .map_or(0, |w| w.address);
        Ok(base + k * text_bytes())
    }

    /// The address of a text value `e` gives, for textstore.asm to read:
    /// the place's own where it sits at fixed addresses, else a staging
    /// copy of it.
    pub(crate) fn text_address(&mut self, e: &ast::Expr) -> Result<u16, LowerError> {
        let o = &e.origin;
        let parts = match crate::calls::user_call(e) {
            Some(c) => self.call_ret(o, c)?,
            None => self.parts(e)?,
        };
        let lv = crate::composite::leaves(self.m.p, &ast::Type::Text, self.m.refs)
            .ok_or_else(|| LowerError::Internal("text with no leaves".into()))?;
        // A wide text place is a text value as it is: its descriptor then
        // its 129 copy bytes (question 996 (a)), which textstore.asm
        // shows through either descriptor the place holds.
        let wide = crate::composite::leaves_saved(self.m.p, &ast::Type::Text, self.m.refs);
        let at_place = |l: &[crate::composite::Leaf]| {
            parts.first().is_some_and(|p| {
                matches!(p, Operand::Abs { address, .. } if l.iter().zip(&parts).all(|(leaf, p)| {
                    matches!(p, Operand::Abs { address: a, .. } if *a == address + leaf.rel)
                }))
            }) && parts.len() == l.len()
        };
        if at_place(&lv) || wide.as_ref().is_some_and(|w| at_place(w)) {
            let Some(Operand::Abs { address, .. }) = parts.first() else {
                unreachable!("at_place checked it");
            };
            return Ok(*address);
        }
        // A staging copy of whichever shape the value has, so an indexed
        // wide place's run reaches the copy whole.
        let shape = match wide.as_ref() {
            Some(w) if parts.len() == w.len() => w,
            _ => &lv,
        };
        let stage = self.text_stage(o)?;
        for (d, s) in abs(stage, shape).into_iter().zip(parts) {
            self.op(o, Op::Copy { dst: d, src: s });
        }
        Ok(stage)
    }

    /// A stored template's descriptor, and each copied hole's offset into
    /// the copies, shape and value.
    #[allow(clippy::type_complexity)]
    fn describe<'e>(
        &mut self,
        e: &'e ast::Expr,
    ) -> Result<(TextDesc, Vec<(u16, Shape, &'e ast::Expr)>), LowerError>
    where
        'a: 'e,
    {
        let mut desc = Vec::new();
        let mut copies = Vec::new();
        let mut at: u16 = 0;
        self.describe_into(e, &mut desc, &mut copies, &mut at)?;
        Ok((desc, copies))
    }

    /// Appends text `e`'s pieces to `desc`, its copies to `copies` from
    /// offset `at`. A hole naming a constant text splices the constant's
    /// own pieces, so its holes are read when shown (04 Revision 1185).
    #[allow(clippy::type_complexity)]
    fn describe_into<'e>(
        &mut self,
        e: &'e ast::Expr,
        desc: &mut TextDesc,
        copies: &mut Vec<(u16, Shape, &'e ast::Expr)>,
        at: &mut u16,
    ) -> Result<(), LowerError>
    where
        'a: 'e,
    {
        let o = &e.origin;
        if let ExprKind::Text(g) = &e.kind {
            let chars = self.glyph_chars(g, o)?;
            if !chars.is_empty() {
                desc.push(DescPiece::Lit(self.literals.index_game(*o, 0, chars)));
            }
            return Ok(());
        }
        let Some(parts) = parts_of(e) else {
            return Err(self.unsupported("a stored text (a value of type `text`)", o));
        };
        for (i, part) in parts {
            match part {
                TemplatePart::Text(g) => {
                    let chars = self.glyph_chars(g, o)?;
                    if !chars.is_empty() {
                        desc.push(DescPiece::Lit(self.literals.index_game(*o, i, chars)));
                    }
                }
                TemplatePart::Hole { value, format } => {
                    if reads_actor(value) {
                        return Err(self.unsupported(
                            "a stored template's hole reading an actor's field (read when shown)",
                            o,
                        ));
                    }
                    let shape = self.hole_shape(value, format.as_deref(), o)?;
                    if shape == Shape::Text
                        && let Some(constant) = constant_text(self.m.p, value)
                    {
                        self.describe_into(constant, desc, copies, at)?;
                        continue;
                    }
                    let when = match crate::fold::fold(self.m.p, value) {
                        Some(_) => Held::Now,
                        None => held(self.m.p, value),
                    };
                    // An element of a base at an index the interpreter
                    // keeps as a step (text_elems.rs): a `var`'s, or a
                    // `let`'s or a table's in ROM. A text taken now is
                    // one too where it is such an element.
                    let elem = match (when, &shape) {
                        (Held::Mixed, _) | (Held::Now, Shape::Text) => true,
                        (Held::Live, _) => self.shown_place(value).is_none(),
                        (Held::Now, _) => false,
                    };
                    if elem && self.elem_hole(value, o)? {
                        let offset = u8::try_from(*at).map_err(|_| {
                            self.unsupported("a stored template's copies past 255 bytes", o)
                        })?;
                        let (piece, index) = self.elem_piece(value, shape, offset, o)?;
                        desc.push(piece);
                        if let Some((ix, wide)) = index {
                            let s = if wide {
                                Shape::U16 { width: 0 }
                            } else {
                                Shape::U8
                            };
                            let bytes = s.bytes();
                            copies.push((*at, s, ix));
                            *at += bytes;
                        }
                        continue;
                    }
                    if when == Held::Mixed {
                        return Err(self.unsupported(
                            "a stored template's hole indexing a local by a place read when shown, or such a place's element at a computed index (question 602 (b))",
                            o,
                        ));
                    }
                    if when == Held::Now {
                        let offset = u8::try_from(*at).map_err(|_| {
                            self.unsupported("a stored template's copies past 255 bytes", o)
                        })?;
                        desc.push(match &shape {
                            Shape::U8 => DescPiece::CopyU8 { offset },
                            Shape::U16 { width } => DescPiece::CopyU16 {
                                offset,
                                width: *width,
                            },
                            Shape::Name(names) => DescPiece::CopyName {
                                offset,
                                names: names.clone(),
                            },
                            Shape::Fixed { bytes, show } => DescPiece::CopyFixed {
                                offset,
                                bytes: *bytes,
                                show: *show,
                            },
                            Shape::Int { ty, show } => DescPiece::CopyInt {
                                offset,
                                ty: *ty,
                                show: *show,
                            },
                            // Its glyphs, as it shows when stored (Revision
                            // 1133).
                            Shape::Text => DescPiece::CopyGlyphs { offset },
                        });
                        let bytes = shape.bytes();
                        copies.push((*at, shape, value));
                        *at += bytes;
                        continue;
                    }
                    let address = self.shown_place(value).ok_or_else(|| {
                        self.unsupported(
                            "a stored template's hole read when shown that is not a `var` or a field of one",
                            o,
                        )
                    })?;
                    desc.push(read_piece(shape, address));
                }
            }
        }
        Ok(())
    }

    /// The running scene's index where the code is a scene's script.
    pub(crate) fn shown_scene(&self) -> Option<usize> {
        match (self.owner, self.routine) {
            (ldh_ir::lir::ScriptOwner::Scene(s), None) => Some(s),
            _ => None,
        }
    }

    /// The fixed address of the place a hole reads when shown: a `var`,
    /// a scene's field, or a field or constant element of one.
    fn shown_place(&self, e: &ast::Expr) -> Option<u16> {
        let scene = self.shown_scene();
        crate::text_statics::place_address(self.m, self.statics, scene, e)
    }

    pub(crate) fn glyph_chars(&self, g: &ast::Glyphs, o: &Origin) -> Result<Vec<char>, LowerError> {
        g.0.iter()
            .map(|g| match g {
                Glyph::Char(c) => Ok(*c),
                Glyph::Named(_) => Err(self.unsupported("a named glyph (`\\g{…}`)", o)),
            })
            .collect()
    }

    /// A hole of shape `shape` shown at once, as K9's piece.
    pub(crate) fn hole_piece(
        &mut self,
        value: &ast::Expr,
        shape: &Shape,
    ) -> Result<TextPiece, LowerError> {
        let o = &value.origin;
        Ok(match shape {
            Shape::Text => TextPiece::Stored {
                address: self.text_address(value)?,
            },
            Shape::U8 => {
                let mut v = self.expr(value)?;
                if v.ty() != Scalar::U8 {
                    v = self.widen(v, Scalar::U8, o)?;
                }
                TextPiece::U8(v)
            }
            Shape::U16 { width } => {
                let mut v = self.expr(value)?;
                if v.ty() != Scalar::U16 {
                    v = self.widen(v, Scalar::U16, o)?;
                }
                TextPiece::U16 {
                    value: v,
                    width: *width,
                }
            }
            Shape::Name(names) => TextPiece::Name {
                value: self.expr(value)?,
                names: names.clone(),
            },
            Shape::Fixed { show, .. } => {
                let mut v = self.expr(value)?;
                if v.ty() != shape.scalar() {
                    v = self.widen(v, shape.scalar(), o)?;
                }
                TextPiece::Fixed {
                    value: v,
                    show: *show,
                }
            }
            Shape::Int { show, .. } => {
                let mut v = self.expr(value)?;
                if v.ty() != shape.scalar() {
                    v = self.widen(v, shape.scalar(), o)?;
                }
                TextPiece::Int {
                    value: v,
                    show: *show,
                }
            }
        })
    }
}

/// `lv`'s leaves at `base`.
fn abs(base: u16, lv: &[crate::composite::Leaf]) -> Vec<Operand> {
    lv.iter()
        .map(|l| Operand::Abs {
            address: base + l.rel,
            ty: l.ty,
        })
        .collect()
}
