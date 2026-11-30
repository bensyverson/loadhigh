//! `await say e [speed s]` and `await dialog e [choice c]` (04 §7 ▸ Fonts
//! in text; 05 ▸ Text and font; the bake-off spec's Dialogue, which 05
//! names for `dialog`). Both type into the scene's message box, `messages
//! rows R at row Y`, on the fixed layer, in the box's font: the game font
//! or a declared fixed one a glyph a cell, or a variable one into the
//! box's owned tiles, its rows × 20 (vartype.rs). In a variable font the
//! text wraps by its glyphs' widths, still at 144 px from column 1; a row
//! is blanked to the blank tile; ▼ is drawn at column 19's left edge, at
//! `max`, once the page's letters are typed; and a `dialog`'s choice stops
//! by name.
//!
//! The box (question 495): rows Y to Y + R − 1, each holding 18 glyphs
//! from column 1 (question 495 (a); 08's W-TEXT-OVERFLOWS row said so
//! until Revision 1310), ▼ (U+25BC, 09 ▸ Fonts) in column 19 of its last
//! row. The text is wrapped
//! by ldh-tables' line breaker at 144 px, 8 px a glyph, and shown a page
//! of R lines at a time, each page starting on a blanked box. A page types
//! a letter every `speed` ticks (2 when the statement names none, the
//! bake-off's), its first letter in the tick it starts; `speed max`, or an
//! A press while it types, draws the rest of the page as fast as the write
//! budget allows, and the rest of the text so. A tick's writes keep to a
//! share of B − H less the tick's open group (box rows blanked first, then
//! letters, then ▼), so they never tear a group that starts on an empty
//! queue; a backlog left by an earlier tick (an `allow tear { }` block's)
//! is not subtracted, so the group can tear behind it (Share). A choice
//! row no share holds goes in alone, in a tick with nothing else queued,
//! for the queue to judge, as a menu's write does. A typed
//! page shows ▼ and waits for A,
//! taken once ▼ has landed (behind a backlog, ticks after it is queued):
//! the next page starts in the tick of the press, and after the last the
//! wait ends. A `dialog` with a choice shows no ▼ on its last page: its
//! options wait instead, on the box's last row (question 498), so a last
//! page that fills the box is followed by one holding the options alone.

use ldh_ir::Button;
use ldh_ir::ast::{AssetId, Expr, ExprKind, Layer, SceneSetting, Speed};
use ldh_ir::lir::{BOX_MORE_COL, BOX_ROW_GLYPHS, BOX_TEXT_COL, FIXED_GLYPH_PX};

use crate::draw::FontKind;
use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::menu::MenuRun;
use crate::share::Share;
use crate::trail::Env;
use crate::vartype::{Typer, VarLine};
use crate::waits::{Run, Step};

/// A box row blanked, from column 0.
pub(crate) const BOX_COLS: usize = ldh_ir::lir::BOX_COLS;
/// The glyphs a box row holds, from column [`TEXT_COL`].
const ROW_GLYPHS: u32 = BOX_ROW_GLYPHS;
const TEXT_COL: i64 = BOX_TEXT_COL;
/// The column of ▼, on the box's last row.
const MORE_COL: i64 = BOX_MORE_COL;
const MORE: char = '\u{25BC}';
/// The ticks a letter takes when the statement names no speed (05 ▸ Text
/// and font: "a game-level constant … not yet fixed"; question 495).
pub const DEFAULT_TICKS: u32 = 2;

/// `ldh help text`: "say and dialog need a box" (`messages rows R at row
/// Y`); the checker does not refuse one without.
const NO_BOX: &str = "a say or dialog in a scene with no message box, which the checker does not refuse (question 495)";
/// The checker types a choice as a list of texts (rulings ▸ Eighty-seventh
/// round 3), so a checked program reaches this only with a list that is no
/// literal, whose texts the interpreter does not store; a hand-made tree
/// with no list at all stops here too.
const CHOICE_LIST: &str =
    "a dialog choice other than a list literal (a named list of texts, an array rule)";
/// A `dialog`'s choice row is a menu of fixed-font cells (menu.rs), which a
/// box in a variable font does not have. The checker refuses one.
const VARIABLE_CHOICE: &str = "a dialog's choice in a message box in a variable font";
/// The pixel a box row's text starts at: column 1's left edge.
const TEXT_PX: u32 = BOX_TEXT_COL as u32 * FIXED_GLYPH_PX;
/// ▼'s pixel on the box's last row: column 19's left edge.
const MORE_PX: u32 = BOX_MORE_COL as u32 * FIXED_GLYPH_PX;

/// A `say` or `dialog` in progress.
pub(crate) struct SayRun {
    /// Each page's lines, each line its glyphs.
    pages: Vec<Vec<Vec<char>>>,
    page: usize,
    /// The next letter: its line of the page, and its place in the line.
    line: usize,
    col: usize,
    /// Ticks a letter, or None for `max`.
    every: Option<u32>,
    /// The steps to wait before the next letter, counted in the ticks the
    /// trail runs, so a frozen trail's draw stands still (05 ▸ Text and
    /// font: "a countdown … in the drawing trail's frame").
    countdown: u32,
    /// The page's box rows blanked so far.
    cleared: u8,
    /// Whether the page is typed and waits for A.
    waiting: bool,
    /// Whether the last page's A is taken and ▼ is yet to be blanked,
    /// which waits for room in the share, not for another A.
    ending: bool,
    /// The queue's mark once the page's last write is queued (queue.rs ▸
    /// Queue::mark): A answers ▼ only once every write of the page has
    /// landed, whether or not the last tick queued any.
    more: u64,
    rows: u8,
    at_row: u8,
    /// The box's font, as its cells keep it (draw.rs ▸ glyph_font).
    font: Option<AssetId>,
    /// A `dialog`'s options, offered once its last page is typed.
    choice: Option<MenuRun>,
    /// A box in a variable font: its typing (vartype.rs), and whether it
    /// types ▼ now, the page's letters done.
    var: Option<Box<Typer>>,
    typing_more: bool,
}

impl<'a> Exec<'_, 'a> {
    /// A `say` or `dialog` of `text`, typed at `speed`, with `choice`'s
    /// options for a `dialog` that has them.
    pub(crate) fn say_run(
        &mut self,
        text: &'a Expr,
        speed: Option<&'a Speed>,
        choice: Option<&'a Expr>,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<SayRun> {
        let (rows, at_row, kind) = self.message_box(at)?;
        let (font, var) = match kind {
            FontKind::Fixed(f) => (f, None),
            FontKind::Variable(f) => (None, Some(self.var_font(f, at)?)),
        };
        let every = match speed {
            None => Some(DEFAULT_TICKS),
            Some(Speed::Max) => None,
            // A count of 0 cannot pace letters: it draws as `max` does.
            Some(Speed::Frames(e)) => {
                let n = self.value(e, env, base)?.int(at)?;
                u32::try_from(n).ok().filter(|&n| n > 0)
            }
        };
        // A say pages a text longer than its box (04 §7 ▸ Wrapping), but
        // shows no more than a text drawn whole may, 128 glyphs (question
        // 920 (a); 862 (b)): the render stops one glyph past them.
        let limit = ldh_tables::MAX_TEXT_GLYPHS;
        let glyphs = self.glyphs_within(text, env, base, usize::from(limit))?;
        if glyphs.len() > usize::from(limit) {
            let limit = u32::from(limit);
            return Err(DebugCheck::SayTooLong { limit }.into());
        }
        let width = |c: char| var.as_ref().map_or(8, |f| f.width(c));
        let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, width, ROW_GLYPHS * 8)
            .into_iter()
            .map(|l| glyphs[l.start..l.end].to_vec())
            .collect();
        let rows_n = usize::from(rows.max(1));
        let mut pages: Vec<Vec<Vec<char>>> = lines.chunks(rows_n).map(<[_]>::to_vec).collect();
        let choice = match choice {
            None => None,
            Some(_) if var.is_some() => return Err(Unsupported::new(VARIABLE_CHOICE, at).into()),
            Some(c) => {
                let ExprKind::Array(items) = &c.kind else {
                    return Err(Unsupported::new(CHOICE_LIST, at).into());
                };
                let mut options = Vec::with_capacity(items.len());
                for i in items {
                    options.push(self.glyphs(i, env, base)?);
                }
                // The options take the box's last row.
                if pages.last().is_some_and(|p| p.len() == rows_n) {
                    pages.push(Vec::new());
                }
                let last_row = i64::from(at_row) + rows_n as i64 - 1;
                Some(MenuRun::choice(options, TEXT_COL, last_row, font))
            }
        };
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        Ok(SayRun {
            pages,
            page: 0,
            line: 0,
            col: 0,
            every,
            countdown: 0,
            cleared: 0,
            waiting: false,
            more: 0,
            ending: false,
            rows,
            at_row,
            font,
            choice,
            var: var.map(|f| Box::new(Typer::new(f, Layer::Fixed, every))),
            typing_more: false,
        })
    }

    /// The current scene's message box, as (rows, first row, font).
    fn message_box(&self, at: &str) -> R<(u8, u8, FontKind)> {
        let scene = &self.model.typed.scenes[self.world.scene_index];
        let found = scene.settings.iter().find_map(|s| match *s {
            SceneSetting::Messages {
                rows, at_row, font, ..
            } => Some((rows, at_row, font)),
            _ => None,
        });
        match found {
            None => Err(Unsupported::new(NO_BOX, at).into()),
            Some((rows, at_row, font)) => Ok((rows, at_row, self.font_kind(font))),
        }
    }
}

impl SayRun {
    /// One tick of the say: in its first, the first page starts; later,
    /// an A press rushes the page being typed or answers ▼. Each tick the
    /// page's clearing goes first, then its letters, then ▼ or the
    /// choice, as far as the tick's share of the budget goes.
    pub(crate) fn step(&mut self, x: &mut Exec<'_, '_>, fresh: bool, at: &str) -> R<Step> {
        let a = !fresh && x.world.pressed(Button::A);
        if fresh {
            self.start_page();
        } else if self.waiting {
            // ▼, and the page before it, must have landed: a press while
            // they wait behind a backlog answers nothing, as a menu's keys
            // wait for its rows (04 §7, Revision 220).
            if !self.ending && (!a || !x.world.queue.landed_through(self.more)) {
                return Ok(Step::Wait);
            }
            if self.page + 1 == self.pages.len() {
                // The last page's A blanks ▼ (04 §7, Revision 1250).
                self.ending = true;
                return if self.blank_more(x, at)? {
                    Ok(Step::Done(crate::value::Val::Unit))
                } else {
                    Ok(Step::Wait)
                };
            }
            self.page += 1;
            self.start_page();
        } else if a {
            self.every = None;
            if let Some(t) = &mut self.var
                && !self.typing_more
            {
                t.every = None;
            }
        }
        let mut share = Share::new(x);
        if !self.clear_rows(x, &mut share, at)? {
            return Ok(Step::Wait);
        }
        let last_row = i64::from(self.at_row) + i64::from(self.rows.max(1)) - 1;
        if self.var.is_some() {
            return self.var_step(x, &mut share, last_row, at);
        }
        self.type_letters(x, &mut share, at)?;
        if self.line < self.pages[self.page].len() {
            return Ok(Step::Wait);
        }
        if self.page + 1 == self.pages.len()
            && let Some(menu) = &self.choice
        {
            let row = menu.row();
            // A row no share holds goes in alone, in a tick with nothing
            // else queued, for the queue to judge, as a menu's write does
            // (menu.rs ▸ draw): waiting for room would wait forever.
            if share.fits(x, Layer::Fixed, (TEXT_COL, last_row), row.len()) < row.len()
                && !share.whole()
            {
                return Ok(Step::Wait);
            }
            share.write(x, (TEXT_COL, last_row), &row, self.font, at)?;
            let menu = self.choice.take().expect("tested above");
            return Ok(Step::Then(Box::new(Run::Menu(menu.drawn()))));
        }
        if share.fits(x, Layer::Fixed, (MORE_COL, last_row), 1) == 0 {
            return Ok(Step::Wait);
        }
        share.write(x, (MORE_COL, last_row), &[MORE], self.font, at)?;
        self.more = x.world.queue.mark();
        self.waiting = true;
        Ok(Step::Wait)
    }

    /// ▼ blanked, if the tick's share holds the write: a cell written
    /// blank in the fixed font, ▼'s owned tile queued as zeros in a
    /// variable one. Whether it was.
    fn blank_more(&mut self, x: &mut Exec<'_, '_>, at: &str) -> R<bool> {
        let mut share = Share::new(x);
        let last = i64::from(self.rows.max(1)) - 1;
        if self.var.is_some() {
            let cost = 16 + x.model.profile().write_budget.entry;
            if cost > share.left() {
                return Ok(false);
            }
            share.spend(cost);
            let tile = last as u16 * BOX_COLS as u16 + MORE_COL as u16;
            x.queue_owned(tile, [0; 8]);
            return Ok(true);
        }
        let row = i64::from(self.at_row) + last;
        if share.fits(x, Layer::Fixed, (MORE_COL, row), 1) == 0 {
            return Ok(false);
        }
        share.write(x, (MORE_COL, row), &[' '], self.font, at)?;
        Ok(true)
    }

    /// A page starts: its box to blank and its first letter due.
    fn start_page(&mut self) {
        self.cleared = 0;
        self.line = 0;
        self.col = 0;
        self.waiting = false;
        self.countdown = 0;
        self.typing_more = false;
        if let Some(t) = &mut self.var {
            let lines = self.pages[self.page]
                .iter()
                .enumerate()
                .map(|(i, l)| VarLine {
                    glyphs: l.clone(),
                    row: i64::from(self.at_row) + i as i64,
                    col: 0,
                    owned: (i * BOX_COLS) as u16,
                    pen: TEXT_PX,
                })
                .collect();
            t.every = self.every;
            t.start(lines);
        }
    }

    /// A step of a box in a variable font, its rows blanked: the page's
    /// letters, then ▼ typed at `max` once they are done, in column 19's
    /// owned tile of the last row, after which the page waits for A.
    fn var_step(
        &mut self,
        x: &mut Exec<'_, '_>,
        share: &mut Share,
        last_row: i64,
        at: &str,
    ) -> R<Step> {
        let t = self.var.as_mut().expect("a box in a variable font");
        t.step(x, share, at)?;
        if !t.done() {
            return Ok(Step::Wait);
        }
        if !self.typing_more {
            self.typing_more = true;
            let last = usize::from(self.rows.max(1)) - 1;
            t.every = None;
            t.start(vec![VarLine {
                glyphs: vec![MORE],
                row: last_row,
                col: 0,
                owned: (last * BOX_COLS) as u16,
                pen: MORE_PX,
            }]);
            t.step(x, share, at)?;
            if !t.done() {
                return Ok(Step::Wait);
            }
        }
        self.more = x.world.queue.mark();
        self.waiting = true;
        Ok(Step::Wait)
    }

    /// The box's rows still to blank, whole rows as the share allows;
    /// whether all are.
    fn clear_rows(&mut self, x: &mut Exec<'_, '_>, share: &mut Share, at: &str) -> R<bool> {
        while self.cleared < self.rows {
            let row = i64::from(self.at_row) + i64::from(self.cleared);
            if share.fits(x, Layer::Fixed, (0, row), BOX_COLS) < BOX_COLS {
                return Ok(false);
            }
            if self.var.is_some() {
                share.blank(x, (0, row), BOX_COLS, at)?;
            } else {
                share.write(x, (0, row), &[' '; BOX_COLS], self.font, at)?;
            }
            self.cleared += 1;
        }
        Ok(true)
    }

    /// This step's letters: at `max`, the rest of the page, each line's
    /// rest in one write, as far as the share goes; else the next letter,
    /// once its countdown has run out (and it waits for a tick with room).
    fn type_letters(&mut self, x: &mut Exec<'_, '_>, share: &mut Share, at: &str) -> R<()> {
        let lines = &self.pages[self.page];
        while self.line < lines.len() {
            let line = &lines[self.line];
            if self.col >= line.len() {
                self.line += 1;
                self.col = 0;
                continue;
            }
            let row = i64::from(self.at_row) + self.line as i64;
            let col = TEXT_COL + self.col as i64;
            let n = match self.every {
                None => share.fits(x, Layer::Fixed, (col, row), line.len() - self.col),
                Some(_) if self.countdown > 0 => {
                    self.countdown -= 1;
                    return Ok(());
                }
                Some(_) => share.fits(x, Layer::Fixed, (col, row), 1),
            };
            if n == 0 {
                return Ok(());
            }
            if let Some(k) = self.every {
                self.countdown = k - 1;
            }
            share.write(x, (col, row), &line[self.col..self.col + n], self.font, at)?;
            self.col += n;
            if self.col >= line.len() {
                self.line += 1;
                self.col = 0;
            }
            if self.every.is_some() {
                return Ok(());
            }
        }
        Ok(())
    }
}
