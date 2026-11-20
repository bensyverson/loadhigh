//! `await say e [speed s]` and `await dialog e [choice c]` (04 §7 ▸ Fonts
//! in text; 05 ▸ Text and font; the bake-off spec's Dialogue, which 05
//! names for `dialog`). Both type into the scene's message box, `messages
//! rows R at row Y`, on the fixed layer, in the game font.
//!
//! The box (question 495): rows Y to Y + R − 1, each holding 18 glyphs
//! from column 1 (08 ▸ W-TEXT-OVERFLOWS: "messages rows 2 holds 36"), ▼
//! (U+25BC, 09 ▸ Fonts) in column 19 of its last row. The text is wrapped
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
use ldh_target::{Write, WriteBudget};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::menu::MenuRun;
use crate::trail::Env;
use crate::waits::{Run, Step};

/// The glyphs a box row holds, from column [`TEXT_COL`].
const ROW_GLYPHS: u32 = 18;
const TEXT_COL: i64 = 1;
/// The column of ▼, on the box's last row.
const MORE_COL: i64 = 19;
/// A box row blanked, from column 0.
pub(crate) const BOX_COLS: usize = 20;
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
    /// The queue group ▼ joined (queue.rs ▸ Queue::open_group): A answers
    /// ▼ only once it has landed.
    more: u64,
    rows: u8,
    at_row: u8,
    /// The box's font, as its cells keep it (draw.rs ▸ glyph_font).
    font: Option<AssetId>,
    /// A `dialog`'s options, offered once its last page is typed.
    choice: Option<MenuRun>,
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
        let (rows, at_row, font) = self.message_box(at)?;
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
        let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, |_| 8, ROW_GLYPHS * 8)
            .into_iter()
            .map(|l| glyphs[l.start..l.end].to_vec())
            .collect();
        let rows_n = usize::from(rows.max(1));
        let mut pages: Vec<Vec<Vec<char>>> = lines.chunks(rows_n).map(<[_]>::to_vec).collect();
        let choice = match choice {
            None => None,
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
            rows,
            at_row,
            font,
            choice,
        })
    }

    /// The current scene's message box, as (rows, first row, font); a box
    /// in a variable font stops by name (draw.rs ▸ glyph_font).
    fn message_box(&self, at: &str) -> R<(u8, u8, Option<AssetId>)> {
        let scene = &self.model.typed.scenes[self.world.scene_index];
        let found = scene.settings.iter().find_map(|s| match *s {
            SceneSetting::Messages {
                rows, at_row, font, ..
            } => Some((rows, at_row, font)),
            _ => None,
        });
        match found {
            None => Err(Unsupported::new(NO_BOX, at).into()),
            Some((rows, at_row, font)) => Ok((rows, at_row, self.glyph_font(font, at)?)),
        }
    }
}

/// What a say may queue in one tick: B less the group header H and less
/// what the tick's group already holds, each entry charged `length + E`
/// as ldh-target's `shape` makes the entries, so a write crossing a page
/// of the map is two (04 §7: `max` draws "as fast as the write budget
/// allows"; question 495; leaf sxXUCw), so it never starves the tick's
/// writes queued before its step (04 §7 ▸ Speed). It tears no group that
/// starts on an empty queue; a backlog an earlier tick left (an
/// `allow tear { }` block's, which drains first) is not part of the open
/// group, so it is not subtracted, and the group can then tear, which
/// question 453 (a) counts (review rv120; rv120_probes.rs ▸
/// rv120_a_say_behind_a_backlog_does_not_tear). The scene's static W for writes queued after it is not
/// computed anywhere yet, so it is 0 here (question 517). A tick flushed
/// with the display off has no budget (04 §7 ▸ Scene start), so there the
/// share is unbounded (review rv97). A menu in the box draws within the
/// same share (question 546 (a), menu.rs).
pub(crate) struct Share {
    left: u32,
    budget: WriteBudget,
    /// Whether nothing is queued in the tick's group yet, by this share
    /// or before it.
    whole: bool,
}

impl Share {
    pub(crate) fn new(x: &Exec<'_, '_>) -> Self {
        let b = x.model.profile().write_budget;
        if x.world.flushed() {
            return Share {
                left: u32::MAX,
                budget: b,
                whole: true,
            };
        }
        let queued = x.world.queue.open_charge();
        Share {
            left: b
                .budget
                .saturating_sub(b.group_header)
                .saturating_sub(queued),
            budget: b,
            whole: queued == 0,
        }
    }

    /// How many of `n` glyphs one write on `layer` from cell (`col`,
    /// `row`) may hold now: the most whose entries' charges fit.
    pub(crate) fn fits(
        &self,
        x: &Exec<'_, '_>,
        layer: Layer,
        (col, row): (i64, i64),
        n: usize,
    ) -> usize {
        let mut k = (self.left.saturating_sub(self.budget.entry) as usize).min(n);
        let Some(address) = x.cell_address(layer, col, row) else {
            // Outside the map: queue_text stops the write itself.
            return k;
        };
        // A page split adds an E, so k shrinks by at most E a split.
        while k > 0 && self.charge(address, k) > self.left {
            k -= 1;
        }
        k
    }

    /// What `n` glyphs from `address` are charged: each entry `shape`
    /// makes, `length + E`.
    fn charge(&self, address: u16, n: usize) -> u32 {
        let length = u16::try_from(n).unwrap_or(u16::MAX);
        let b = &self.budget;
        b.shape(Write { address, length })
            .into_iter()
            .map(|e| b.charge(e))
            .sum()
    }

    /// Whether nothing is queued in the tick's group yet: a write that
    /// does not fit even then never will.
    pub(crate) fn whole(&self) -> bool {
        self.whole
    }

    /// One write of `n` glyphs in the box's `font`, through the queue.
    fn write(
        &mut self,
        x: &mut Exec<'_, '_>,
        (col, row): (i64, i64),
        glyphs: &[char],
        font: Option<AssetId>,
        at: &str,
    ) -> R<()> {
        self.write_on(x, Layer::Fixed, (col, row), glyphs, font, at)
    }

    /// One write of `n` glyphs in `font` on `layer`, through the queue.
    pub(crate) fn write_on(
        &mut self,
        x: &mut Exec<'_, '_>,
        layer: Layer,
        (col, row): (i64, i64),
        glyphs: &[char],
        font: Option<AssetId>,
        at: &str,
    ) -> R<()> {
        let charge = match x.cell_address(layer, col, row) {
            Some(address) => self.charge(address, glyphs.len()),
            None => glyphs.len() as u32 + self.budget.entry,
        };
        self.left = self.left.saturating_sub(charge);
        self.whole = false;
        x.queue_text(Some(layer), col, row, glyphs, font, at)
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
            if !a || !x.world.queue.landed(self.more) {
                return Ok(Step::Wait);
            }
            if self.page + 1 == self.pages.len() {
                return Ok(Step::Done(crate::value::Val::Unit));
            }
            self.page += 1;
            self.start_page();
        } else if a {
            self.every = None;
        }
        let mut share = Share::new(x);
        if !self.clear_rows(x, &mut share, at)? {
            return Ok(Step::Wait);
        }
        self.type_letters(x, &mut share, at)?;
        if self.line < self.pages[self.page].len() {
            return Ok(Step::Wait);
        }
        let last_row = i64::from(self.at_row) + i64::from(self.rows.max(1)) - 1;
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
        self.more = x.world.queue.open_group();
        self.waiting = true;
        Ok(Step::Wait)
    }

    /// A page starts: its box to blank and its first letter due.
    fn start_page(&mut self) {
        self.cleared = 0;
        self.line = 0;
        self.col = 0;
        self.waiting = false;
        self.countdown = 0;
    }

    /// The box's rows still to blank, whole rows as the share allows;
    /// whether all are.
    fn clear_rows(&mut self, x: &mut Exec<'_, '_>, share: &mut Share, at: &str) -> R<bool> {
        while self.cleared < self.rows {
            let row = i64::from(self.at_row) + i64::from(self.cleared);
            if share.fits(x, Layer::Fixed, (0, row), BOX_COLS) < BOX_COLS {
                return Ok(false);
            }
            share.write(x, (0, row), &[' '; BOX_COLS], self.font, at)?;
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
