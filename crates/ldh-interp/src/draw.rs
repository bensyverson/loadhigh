//! The drawing statements as far as the trace's compared state needs them
//! (04 ▸ 7): what reaches the record is the write queue's program-level
//! state (06 ▸ Trace format ▸ `display`; queue.rs), never pixels, which
//! frame.rs draws from the cells the queue lands.

use ldh_ir::ast::{
    Arg, AssetData, AssetId, Builtin, Call, Expr, ExprKind, FontWidth, Layer, TemplatePart,
    TextStmt, default_text_layer, fixed_layer,
};
use ldh_target::Write;

use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::queue::Append;
use crate::screen::Cell;
use crate::text_format::{Shown, Sink};
use crate::trail::Env;
use crate::value::Val;

/// What a text on a `double` map's background stops as: its writes go to
/// the `double` lane, which queue.rs does not build (question 450).
const TEXT_DOUBLE: &str = "a text on a `double` map (the `double` lane)";

/// A variable font draws letter by letter into tiles the text owns (04 §7
/// ▸ Fonts in text). A message box in one types (vartype.rs); a `text` in
/// one, a primitive wait over owned tiles of its own, is not built (leaf
/// Wd6vYo's note).
pub(crate) const VARIABLE_FONT: &str = "a text in a variable font (its renderer is not built)";

/// The font a text draws in, by kind (04 §7 ▸ Fonts in text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FontKind {
    /// The game font (None) or a declared fixed font, as a cell keeps it.
    Fixed(Option<AssetId>),
    /// A variable font, which draws letter by letter into owned tiles.
    Variable(AssetId),
}

impl<'a> Exec<'_, 'a> {
    /// `text e at (x, y)`: its glyphs written from cell (x, y) of its
    /// layer's map, one byte a glyph, through the write queue (04 §7).
    pub(crate) fn text_stmt(&mut self, t: &'a TextStmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let at = self.text(&t.text.origin);
        let font = self.glyph_font(t.font, at)?;
        let glyphs = self.text_glyphs(&t.text, env, base)?;
        let col = self.value(&t.x, env, base)?.int(at)?;
        let row = self.value(&t.y, env, base)?.int(at)?;
        // Judged here too, as a text the renderer cannot draw yet is not
        // queued: at its first row only when its glyphs are not drawn.
        let layer = t.layer.unwrap_or(self.text_layer());
        let n = glyphs.as_ref().map_or(0, Vec::len);
        self.fixed_rows_shown(layer, col, row, n)?;
        if let Some(g) = glyphs {
            self.drawn_whole(&g)?;
            self.queue_text(t.layer, col, row, &g, font, at)?;
        }
        Ok(Flow::Next)
    }

    /// The font a text naming `font` draws in, as its cells keep it: None
    /// for the game font (no font named, or the one `game { font: … }`
    /// names), else the declared fixed font. A variable font stops by name
    /// (a box in one is say.rs's, through [`Self::font_kind`]).
    pub(crate) fn glyph_font(&self, font: Option<AssetId>, at: &str) -> R<Option<AssetId>> {
        match self.font_kind(font) {
            FontKind::Fixed(f) => Ok(f),
            FontKind::Variable(_) => Err(Unsupported::new(VARIABLE_FONT, at).into()),
        }
    }

    /// Which kind of font a text naming `font` draws in: the game font
    /// (None) or a declared fixed font, or a variable one.
    pub(crate) fn font_kind(&self, font: Option<AssetId>) -> FontKind {
        let Some(f) = font else {
            return FontKind::Fixed(None);
        };
        if self.model.typed.game.as_ref().and_then(|g| g.font) == Some(f) {
            return FontKind::Fixed(None);
        }
        match &self.model.typed.assets[f.index()].data {
            AssetData::Font {
                width: FontWidth::Variable,
            } => FontKind::Variable(f),
            _ => FontKind::Fixed(Some(f)),
        }
    }

    /// Text `e`'s glyphs. A text the renderer cannot draw yet (a hole of
    /// a type or format it does not draw, a named glyph) stops only a run
    /// whose record carries `display`; elsewhere it is not queued (None),
    /// so such a run goes on without its charge. Every other stop stops
    /// every run, `ldh test`'s included (review rv115 F4).
    fn text_glyphs(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<Option<Vec<char>>> {
        match self.glyphs(e, env, base) {
            Ok(g) => Ok(Some(g)),
            Err(Fault::Unsupported(u)) if !self.world.shape.display && undrawn(&u) => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// `glyphs` from cell (`col`, `row`) of `layer`'s map: the fixed
    /// layer when the scene declares a `hud`, else the background, unless
    /// the text names one (04 §7). The background is the first hardware
    /// map and the fixed layer the second, a row of either at its row
    /// (open question 451). A text whose glyphs the map has no cells for
    /// is a debug check (question 465), as is one on the fixed layer in
    /// none of its declared rows (question 579). Every text, menu and say
    /// draws through here, each glyph in `font` ([`Self::glyph_font`]).
    pub(crate) fn queue_text(
        &mut self,
        layer: Option<Layer>,
        col: i64,
        row: i64,
        glyphs: &[char],
        font: Option<AssetId>,
        at: &str,
    ) -> R<()> {
        let n = u32::try_from(glyphs.len()).unwrap_or(u32::MAX);
        let layer = layer.unwrap_or(self.text_layer());
        self.fixed_rows_shown(layer, col, row, glyphs.len())?;
        if layer == Layer::Bg && self.scene_map_is_double() {
            return Err(Unsupported::new(TEXT_DOUBLE, at).into());
        }
        let outside = || DebugCheck::TextOutsideMap {
            col,
            row,
            glyphs: n,
        };
        // More glyphs than the map has cells is outside it from any cell;
        // a render stops one past them (text_format.rs ▸ Shown), so the
        // whole count is not known (review rv118 F2).
        if glyphs.len() > self.map_cells() {
            let cells = u32::try_from(self.map_cells()).unwrap_or(u32::MAX);
            return Err(DebugCheck::TextPastMap { col, row, cells }.into());
        }
        let maps = &self.model.profile().maps;
        let address = self.cell_address(layer, col, row).ok_or_else(outside)?;
        let row = self.map_row(layer, row);
        // Its glyphs run on from column 31 into the next row, as its bytes
        // do, but not past the map's last cell (question 465; the checker refuses the constant case, D-TEXT-OUTSIDE-MAP).
        let cells = u32::from(maps.width_tiles) * u32::from(maps.height_tiles);
        let first = u32::try_from(row).unwrap_or(0) * u32::from(maps.width_tiles)
            + u32::try_from(col).unwrap_or(0);
        if first + n > cells {
            return Err(outside().into());
        }
        let length = u16::try_from(n).map_err(|_| outside())?;
        let cells: Vec<Cell> = glyphs.iter().map(|&c| Cell::Glyph(c, font)).collect();
        self.queue_write(Write { address, length }, Some(&cells))
    }

    /// A `text` or `center` of `glyphs` past the language's limit for a
    /// text drawn whole (rulings ▸ Hundred-eleventh round 2, question 862
    /// (b); 04 §7) stops with `text_too_long`; one past the map's cells is
    /// left to [`Self::queue_text`]'s `TextPastMap`, as a render stops one
    /// glyph past them.
    fn drawn_whole(&self, glyphs: &[char]) -> R<()> {
        let limit = usize::from(ldh_tables::MAX_TEXT_GLYPHS);
        if glyphs.len() > limit && glyphs.len() <= self.map_cells() {
            return Err(DebugCheck::DrawnTooLong {
                glyphs: u32::try_from(glyphs.len()).unwrap_or(u32::MAX),
                limit: limit as u32,
            }
            .into());
        }
        Ok(())
    }

    /// The cells of one hardware map, which no text drawn whole may pass
    /// (question 465): a render for a draw stops one glyph past them.
    pub(crate) fn map_cells(&self) -> usize {
        let maps = &self.model.profile().maps;
        usize::from(maps.width_tiles) * usize::from(maps.height_tiles)
    }

    /// The map row of `layer`'s screen row `row`: the background's is the
    /// row, and the fixed layer's the window map's row that shows it
    /// (screen.rs ▸ fixed_map_row; question 917 (a)), the row itself where
    /// the fixed layer does not cover it.
    pub(crate) fn map_row(&self, layer: Layer, row: i64) -> i64 {
        match (layer, u16::try_from(row)) {
            (Layer::Fixed, Ok(r)) => {
                crate::screen::fixed_map_row(self.model, self.world, r).map_or(row, i64::from)
            }
            _ => row,
        }
    }

    /// The video address of cell (`col`, `row`) of `layer`'s map: the
    /// background is the first hardware map and the fixed layer the second
    /// (question 451), a screen row of it at its window-map row
    /// ([`Self::map_row`]). None for a cell the map does not have.
    pub(crate) fn cell_address(&self, layer: Layer, col: i64, row: i64) -> Option<u16> {
        let map = match layer {
            Layer::Bg => 0,
            Layer::Fixed => 1,
        };
        let row = self.map_row(layer, row);
        let maps = &self.model.profile().maps;
        u16::try_from(col)
            .ok()
            .zip(u16::try_from(row).ok())
            .and_then(|(c, r)| maps.cell_address(map, c, r))
    }

    /// The layer a text without `on` draws on: the fixed layer when the
    /// scene declares one (a `hud` or `messages`), else the background.
    pub(crate) fn text_layer(&self) -> Layer {
        default_text_layer(&self.model.typed.scenes[self.world.scene_index].settings)
    }

    /// A draw of `n` glyphs on `layer` from cell (`col`, `row`): a debug
    /// check when it is on the fixed layer and a row it reaches, running
    /// on from the map's last column into the next (question 451 (c)), is
    /// none of the rows the scene declares, which the fixed layer does not
    /// show (rulings ▸ Ninety-second round 6, question 579 (b)); a scene
    /// with no fixed layer declares none (leaf o3jjsG). The checker refuses
    /// the constant case in the scene's own bodies and in the procs, tasks
    /// and actors it runs (leaf WnX6Em), and there any text on fixed in a
    /// scene with no fixed layer (leaf sxXUCw), D-FIXED-ROW-UNDECLARED; this
    /// judges what it cannot see: a row known only at run time.
    /// A cell outside the map is the caller's TextOutsideMap.
    fn fixed_rows_shown(&self, layer: Layer, col: i64, row: i64, n: usize) -> R<()> {
        if layer != Layer::Fixed {
            return Ok(());
        }
        let settings = &self.model.typed.scenes[self.world.scene_index].settings;
        let rows = fixed_layer(settings).rows(&self.model.profile().screen);
        let width = i64::from(self.model.profile().maps.width_tiles);
        let reach = match (col, i64::try_from(n)) {
            (0.., Ok(n @ 1..)) if col < width => (col + n - 1) / width,
            _ => 0,
        };
        for r in row..=row.saturating_add(reach) {
            if !u16::try_from(r).is_ok_and(|r| rows.contains(&r)) {
                return Err(DebugCheck::FixedRowUndeclared { row: r }.into());
            }
        }
        Ok(())
    }

    /// Whether the scene's map is `double`, whose writes go to the lane
    /// queue.rs does not build.
    pub(crate) fn scene_map_is_double(&self) -> bool {
        self.world
            .scene_map
            .and_then(|a| match &self.model.typed.assets[a.index()].data {
                ldh_ir::ast::AssetData::Map(m) => Some(m.storage.double),
                _ => None,
            })
            .unwrap_or(false)
    }

    /// A background write into this tick's group, opted in to tearing
    /// when the scene is declared `allow tear` or the write is made inside
    /// an `allow tear { }` block (question 518); `cells` are what it
    /// writes, or None for tile data.
    pub(crate) fn queue_write(&mut self, w: Write, cells: Option<&[Cell]>) -> R<()> {
        self.queue_append(w, cells, false)
    }

    /// [`Exec::queue_write`] of `w`, its cells one byte repeated, queued
    /// as fill records (question 812 (b)).
    pub(crate) fn queue_fill(&mut self, w: Write, cells: &[Cell]) -> R<()> {
        self.queue_append(w, Some(cells), true)
    }

    fn queue_append(&mut self, w: Write, cells: Option<&[Cell]>, fill: bool) -> R<()> {
        let how = self.append_how(fill);
        let b = &self.model.profile().write_budget;
        let world = &mut *self.world;
        world.queue.write(b, w, how, cells, &mut world.screen);
        Ok(())
    }

    /// Owned tile `n`'s 16 bytes of tile data, `rows` its pixels, through
    /// the write queue as one entry (vartype.rs). Its address is a stand-in
    /// that only shapes the entry: tile data 16-aligned is never split.
    pub(crate) fn queue_owned(&mut self, n: u16, rows: [u8; 8]) {
        let how = self.append_how(false);
        let b = &self.model.profile().write_budget;
        let w = crate::vartype::owned_write(n);
        let world = &mut *self.world;
        world
            .queue
            .write_owned(b, w, how, (n, rows), &mut world.screen);
    }

    fn append_how(&self, fill: bool) -> Append {
        let allow = self.model.typed.scenes[self.world.scene_index].allow_tear || self.tear.now;
        Append {
            allow_tear: allow,
            flushed: self.world.flushed(),
            column: false,
            fill,
        }
    }

    /// The glyphs text `e` renders to, for a draw of it whole: as far as
    /// one past the map's cells, which [`Exec::queue_text`] stops.
    pub(crate) fn glyphs(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<Vec<char>> {
        let room = self.map_cells();
        self.glyphs_within(e, env, base, room)
    }

    /// The glyphs text `e` renders to, as far as one past `room`
    /// (text_format.rs ▸ Shown): a literal's characters, a template's with
    /// each hole shown now (text.rs ▸ show_now), and a stored text's with
    /// its holes read now (text.rs ▸ render).
    pub(crate) fn glyphs_within(
        &mut self,
        e: &'a Expr,
        env: &mut Env,
        base: usize,
        room: usize,
    ) -> R<Vec<char>> {
        let at = self.text(&e.origin);
        let g = match &e.kind {
            ExprKind::Text(s) => {
                let mut g = Shown::new(room);
                g.glyphs(s, at)?;
                g.done()?
            }
            // Pong's `center(if p1 == 5 { "YOU WIN" } else { "CPU WINS" }, 8)`.
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let pick = if self.value(cond, env, base)?.truth(at)? {
                    then
                } else {
                    otherwise
                };
                // Weighed as a nesting form is (depth.rs).
                self.deeper(crate::depth::FORM_WEIGHT, at)?;
                let n = self.glyphs_within(pick, env, base, room);
                self.shallower(crate::depth::FORM_WEIGHT);
                return n;
            }
            ExprKind::Template(parts) => {
                let mut g = Shown::new(room);
                for p in parts {
                    if g.full() {
                        break;
                    }
                    match p {
                        TemplatePart::Text(s) => g.glyphs(s, at)?,
                        TemplatePart::Hole { value, format } => {
                            self.show_now(value, format.as_deref(), env, base, at, &mut g)?;
                        }
                    }
                }
                g.done()?
            }
            // A stored text: a name, a field, a call's result.
            _ => match self.value(e, env, base)? {
                Val::Text(t) => self.render(&t, env, at, room)?,
                _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
            },
        };
        Ok(g)
    }

    /// A built-in called as a statement: `center(s, row)`, which draws as
    /// `text` does, and `settile` (assets.rs).
    pub(crate) fn builtin_stmt(
        &mut self,
        b: Builtin,
        c: &'a Call,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        match (b, c.args.as_slice()) {
            (Builtin::Center, [Arg::Value(text), Arg::Value(row)]) => {
                let glyphs = self.text_glyphs(text, env, base)?;
                let row = self.value(row, env, base)?.int(at)?;
                if let Some(g) = glyphs {
                    // A background row, the text centered on the screen's
                    // width, from column 0 when it is wider (question 451).
                    let width = i64::from(self.model.profile().screen.width_tiles);
                    let col = ((width - g.len() as i64) / 2).max(0);
                    self.drawn_whole(&g)?;
                    self.queue_text(Some(Layer::Bg), col, row, &g, None, at)?;
                }
                Ok(Flow::Next)
            }
            (Builtin::Settile, [Arg::Value(m), Arg::Value(x), Arg::Value(y), Arg::Value(t)]) => {
                let vals = vec![
                    self.value(m, env, base)?,
                    self.value(x, env, base)?,
                    self.value(y, env, base)?,
                    self.value(t, env, base)?,
                ];
                self.settile(&vals, at)?;
                Ok(Flow::Next)
            }
            (Builtin::Repaint, [Arg::Value(m), Arg::Value(x), Arg::Value(y)]) => {
                let vals = vec![
                    self.value(m, env, base)?,
                    self.value(x, env, base)?,
                    self.value(y, env, base)?,
                ];
                self.repaint(&vals, at)?;
                Ok(Flow::Next)
            }
            (Builtin::ClearEdits, [Arg::Value(m)]) => {
                let m = self.value(m, env, base)?;
                self.clear_edits(&m, at)?;
                Ok(Flow::Next)
            }
            (Builtin::Clear(layer), []) => {
                self.clear(layer, at)?;
                Ok(Flow::Next)
            }
            (Builtin::Blit, [Arg::Value(p), Arg::Value(c), Arg::Value(r)]) => {
                self.blit_stmt([p, c, r], env, base, at)
            }
            (Builtin::Save | Builtin::Restore, [Arg::Value(slot)]) => {
                let slot = self.value(slot, env, base)?;
                if b == Builtin::Save {
                    self.save_slot(&slot, env, at)?;
                } else {
                    self.restore_slot(&slot, at)?;
                }
                Ok(Flow::Next)
            }
            (Builtin::Reseed(stream), [Arg::Value(n)]) => {
                let n = self.value(n, env, base)?.int(at)?;
                self.reseed(stream, n, at)?;
                Ok(Flow::Next)
            }
            (Builtin::Canvas(op), args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    let Arg::Value(x) = a else {
                        return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                    };
                    vals.push(self.value(x, env, base)?);
                }
                self.canvas_op(op, &vals, at)?;
                Ok(Flow::Next)
            }
            _ => Err(Unsupported::new("a built-in called as a statement", at).into()),
        }
    }
}

/// Whether `u` is a text the renderer cannot draw yet, rather than a stop
/// met evaluating it.
fn undrawn(u: &Unsupported) -> bool {
    crate::text::UNDRAWN.contains(&u.what)
}
