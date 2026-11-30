//! D-TEXT-OUTSIDE-MAP (rulings ▸ Eighty-eighth round 6, question 465): a
//! `text … at (c, r)` or `center(t, r)` the checker can see runs outside
//! the hardware's tile map. A column or a row that is a constant at or past
//! the map's size is refused at the coordinate; a text of known width from
//! a constant cell whose last glyph lands past the map's last cell is
//! refused at the text. A text runs on from the map's last column into the
//! next row, as its bytes do (question 451 (c)), so only the map's last
//! cell bounds it. Rows past the screen stay legal: the camera can scroll
//! them into view. What is not known until the run is the interpreter's
//! debug check, `text_outside_map`.
//!
//! D-TEXT-TOO-LONG (rulings ▸ Ninety-fourth round 1, question 604 (a);
//! Hundred-sixteenth round 1, question 920 (a)): a `say`'s or `dialog`'s
//! text of known width past 128 glyphs, the limit for a text drawn whole
//! (question 862 (b)), wherever it starts, since a say pages through its
//! box. It was the map's cells, 1,024 on `dmg`, until question 920 (a).
//! What is not known until the run is the interpreter's `text_too_long`.
//!
//! A text's width is known when it is a literal, or a template whose every
//! hole is an integer with a width no value of its type passes (`{n:3}` on
//! a `u8`); a template's other holes have widths of their values. A width
//! past the most a width may be (`holes.rs ▸ MOST`) is no width, so the
//! text's width is unknown through it: D-HOLE-FORMAT has that fault alone
//! (review rv225 F3). A width counts glyphs, escapes read and marks
//! composed (glyphs.rs; review rv104 F1).

use ldh_diag::Code;
use ldh_ir::ast::{
    Arg as IrArg, Builtin, Call as IrCall, Callee as IrCallee, Expr as Typed, ExprKind as TKind,
    FontWidth, Glyph, Glyphs, Origin, TemplatePart, Type,
};
use ldh_ir::lir::{BOX_ROW_GLYPHS, BOX_ROW_PX, FIXED_GLYPH_PX};
use ldh_tables::Scalar;

use super::{Elab, Reported, Val};

impl Elab<'_, '_> {
    /// `text t at (x, y)`, typed: its refusal when it runs outside the map.
    pub(super) fn text_bounds(&mut self, t: &Typed, x: &Typed, y: &Typed) -> Result<(), Reported> {
        let col = self.map_coordinate(x, Axis::Column)?;
        let row = self.map_coordinate(y, Axis::Row)?;
        match (col, row) {
            (Some(c), Some(r)) => self.text_past_last_cell(t, c, r),
            _ => Ok(()),
        }
    }

    /// `center(t, row)`, typed: centered on the screen's width, from column
    /// 0 when it is wider (question 451).
    pub(super) fn center_bounds(&mut self, t: &Typed, row: &Typed) -> Result<(), Reported> {
        let Some(r) = self.map_coordinate(row, Axis::Row)? else {
            return Ok(());
        };
        let Some(n) = glyph_width(t) else {
            return Ok(());
        };
        let width = u32::from(profile().screen.width_tiles);
        let c = width.saturating_sub(n) / 2;
        self.text_past_last_cell(t, c, r)
    }

    /// `center(…)` at `origin`, its arguments typed: the call, or its
    /// refusal.
    pub(super) fn centered(&mut self, origin: Origin, ret: Type, args: Vec<IrArg>) -> Val {
        if let [IrArg::Value(t), IrArg::Value(row)] = args.as_slice()
            && let Err(why) = self.center_bounds(t, row)
        {
            return Val::Typed(self.error_expr_of(origin, ret, why));
        }
        Val::Typed(Typed {
            ty: ret,
            origin,
            kind: TKind::Call(IrCall {
                callee: IrCallee::Builtin(Builtin::Center),
                args,
            }),
        })
    }

    /// Coordinate `e` on `axis`, when it is a constant: refused at or past
    /// the map's size.
    fn map_coordinate(&mut self, e: &Typed, axis: Axis) -> Result<Option<u32>, Reported> {
        let Some(v) = self.constant_value(e) else {
            return Ok(None);
        };
        let Ok(v) = u32::try_from(v) else {
            return Ok(None);
        };
        let size = axis.size();
        if v < size {
            return Ok(Some(v));
        }
        let (last, value) = ((size - 1).to_string(), v.to_string());
        let (lastcol, lastrow) = last_cell();
        let d = self.catalog_also(
            Code::TextOutsideMap,
            e.origin,
            &[
                ("axis", axis.word()),
                ("value", &value),
                ("target", profile().target.name()),
                ("last", &last),
                ("lastcol", &lastcol),
                ("lastrow", &lastrow),
            ],
        );
        Err(self.report(d))
    }

    /// Text `t` from cell (`c`, `r`), each within the map: refused when its
    /// width is known and its last glyph lands past the map's last cell.
    fn text_past_last_cell(&mut self, t: &Typed, c: u32, r: u32) -> Result<(), Reported> {
        let Some(n) = glyph_width(t) else {
            return Ok(());
        };
        let maps = &profile().maps;
        let (w, h) = (u32::from(maps.width_tiles), u32::from(maps.height_tiles));
        if r * w + c + n <= w * h {
            return Ok(());
        }
        let (lastcol, lastrow) = last_cell();
        let d = self.catalog(
            Code::TextOutsideMap,
            text_origin(t),
            &[
                ("glyphs", &n.to_string()),
                ("col", &c.to_string()),
                ("row", &r.to_string()),
                ("target", profile().target.name()),
                ("lastcol", &lastcol),
                ("lastrow", &lastrow),
            ],
        );
        Err(self.report(d))
    }

    /// The text of a `say` or `dialog` (`form`), typed: refused when its
    /// width is known and past 128 glyphs, the limit for a text drawn
    /// whole (D-TEXT-TOO-LONG; question 920 (a)). A say pages through its
    /// box, so no cell bounds it.
    pub(super) fn say_length(&mut self, t: Typed, form: &str) -> Result<Typed, Reported> {
        let Some(n) = glyph_width(&t) else {
            return Ok(t);
        };
        let limit = u32::from(ldh_tables::MAX_TEXT_GLYPHS);
        if n <= limit {
            self.say_wrap(&t, form);
            return Ok(t);
        }
        let d = self.catalog(
            Code::TextTooLong,
            text_origin(&t),
            &[
                ("form", form),
                ("glyphs", &n.to_string()),
                ("limit", &limit.to_string()),
            ],
        );
        Err(self.report(d))
    }

    /// W-TEXT-WRAPS at a literal `t` whose first line wraps in a fixed
    /// font's box: the line's glyphs, and the first line it wraps to. A
    /// variable font's box wraps by glyph widths, which the checker has not
    /// got, so none is given there; a callable's or an actor's is held
    /// until the scenes that run it are known (callee_rows.rs).
    fn say_wrap(&mut self, t: &Typed, form: &str) {
        let Some(glyphs) = literal_glyphs(t) else {
            return;
        };
        let chars: Vec<char> = glyphs
            .0
            .iter()
            .map(|g| match g {
                Glyph::Char(c) => *c,
                Glyph::Named(_) => NAMED_GLYPH,
            })
            .collect();
        let lines = ldh_tables::wrap(&chars, |_| FIXED_GLYPH_PX, BOX_ROW_PX);
        let Some(first) = lines.first() else {
            return;
        };
        if lines.len() < 2 {
            return;
        }
        let text = Glyphs(glyphs.0[first.start..first.end].to_vec()).to_string();
        let (glyphs, room) = (glyphs.len().to_string(), BOX_ROW_GLYPHS.to_string());
        let at = first.end.to_string();
        let d = self.catalog(
            Code::TextWraps,
            text_origin(t),
            &[
                ("form", form),
                ("glyphs", &glyphs),
                ("room", &room),
                ("first", &text),
                ("at", &at),
            ],
        );
        match self.scene_layer.as_ref().map(|s| s.box_font) {
            Some(Some(FontWidth::Variable)) => {}
            Some(_) => {
                self.report(d);
            }
            None if self.quiet => {}
            None => {
                let held = (text_origin(t), self.label.clone(), d);
                self.held_wraps.push(held);
            }
        }
    }
}

/// A named glyph (`\g{heart}`) in a wrap: one glyph of no break class, as
/// L-WORD-WIDER-THAN-BOX reads it.
const NAMED_GLYPH: char = '\u{E000}';

/// A literal text's glyphs, through a conversion; a template has none.
fn literal_glyphs(t: &Typed) -> Option<&Glyphs> {
    match &t.kind {
        TKind::Text(glyphs) => Some(glyphs),
        TKind::Convert { value, .. } => literal_glyphs(value),
        _ => None,
    }
}

/// A map coordinate's axis.
#[derive(Clone, Copy)]
enum Axis {
    Column,
    Row,
}

impl Axis {
    fn word(self) -> &'static str {
        match self {
            Axis::Column => "column",
            Axis::Row => "row",
        }
    }

    /// The map's cells along this axis.
    fn size(self) -> u32 {
        let maps = &profile().maps;
        u32::from(match self {
            Axis::Column => maps.width_tiles,
            Axis::Row => maps.height_tiles,
        })
    }
}

/// The profile of the target the checker checks for (as voices.rs and
/// effects/budget.rs read it): a 32 by 32 cell map on `dmg`.
fn profile() -> &'static ldh_target::Profile {
    crate::check_sources::DEFAULT_TARGET.profile()
}

/// The map's last cell's column and row, as text.
fn last_cell() -> (String, String) {
    (
        (Axis::Column.size() - 1).to_string(),
        (Axis::Row.size() - 1).to_string(),
    )
}

/// Where text `t` is written: the expression a conversion wraps.
pub(super) fn text_origin(t: &Typed) -> Origin {
    match &t.kind {
        TKind::Convert { value, .. } => text_origin(value),
        _ => t.origin,
    }
}

/// The glyphs text `t` shows, when every value of it shows as many: a
/// literal's glyphs, its escapes read (glyphs.rs), not its characters as
/// written.
pub(super) fn glyph_width(t: &Typed) -> Option<u32> {
    let count = |g: &Glyphs| u32::try_from(g.len()).ok();
    match &t.kind {
        TKind::Text(s) => count(s),
        TKind::Template(parts) => parts.iter().try_fold(0u32, |n, p| {
            let w = match p {
                TemplatePart::Text(s) => count(s)?,
                TemplatePart::Hole { value, format } => hole_width(&value.ty, format.as_deref()?)?,
            };
            n.checked_add(w)
        }),
        TKind::Convert { value, .. } => glyph_width(value),
        _ => None,
    }
}

/// A hole's width: its format's, `3` or `03`, when no value of number
/// type `ty` prints wider (a fixed-point value's widest shortest decimal,
/// question 789: `-127.996`, `-32767.996`). A width past the most a width
/// may be is no width the ROM builds (holes.rs ▸ `MOST`), so the text's
/// width is not known through it: D-HOLE-FORMAT has that fault alone
/// (review rv225 F3).
fn hole_width(ty: &Type, format: &str) -> Option<u32> {
    let width: u32 = format
        .parse()
        .ok()
        .filter(|w| *w <= crate::holes::MOST)
        .filter(|_| format.bytes().all(|b| b.is_ascii_digit()))?;
    let widest = match ty {
        Type::Scalar(Scalar::U8) => 3,
        Type::Scalar(Scalar::I8) => 4,
        Type::Scalar(Scalar::U16) => 5,
        Type::Scalar(Scalar::I16) => 6,
        Type::Scalar(Scalar::U32) => 10,
        Type::Scalar(Scalar::I32) => 11,
        Type::Scalar(Scalar::Fx) => 8,
        Type::Scalar(Scalar::Px) => 10,
        _ => return None,
    };
    (widest <= width).then_some(width)
}
