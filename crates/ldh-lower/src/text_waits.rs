//! `await say`, `await dialog` and `await menu` (04 §7 ▸ Fonts in text,
//! §9; patterns.md Errata 111). Each site is a [`TextWait`] the backend's
//! step runs once in the tick of the `await` and once in each later tick
//! its trail runs, as the interpreter's built-in frame is stepped (ldh-interp
//! waits.rs): [`Op::TextWaitStart`], then a block of [`Op::TextWaitStep`]
//! that goes on when the step ended the wait and yields back to itself
//! otherwise. What the interpreter decides at the `await` is decided
//! here: a say's text wrapped by ldh-tables' line breaker and paged
//! (say.rs), a menu's first cursor, its disabled items and its first
//! drawing (menu.rs); so the texts are literals and the options
//! constants, and what is not is refused by name (the menu's part is
//! text_menus.rs). A `messages` box down to the screen's last row shows
//! through the window from line 8Y (patterns.md Errata 112), so the fixed
//! layer's cells are placed in the window's map accordingly
//! ([`Lower::fixed_cell`]).

use ldh_ir::ast::{self, ExprKind, Glyph, Layer, Origin, SceneSetting, Speed, TemplatePart};
use ldh_ir::lir::{
    Cond, MenuWait, Op, SayWait, ScriptOwner, StoredSay, Symbol, TEXT_WAIT_STATE, Term, TextWait,
    TextWaitRun,
};
use ldh_tables::Scalar;
use ldh_target::Profile;

use crate::LowerError;
use crate::code::Lower;
use crate::fold::fold;
use crate::text::MAX_TEXT;

/// The glyphs a box row holds, from [`TEXT_COL`] (ldh-interp say.rs).
pub(crate) const ROW_GLYPHS: u32 = 18;
pub(crate) const TEXT_COL: i64 = 1;
/// ▼'s column, on the box's last row.
const MORE_COL: i64 = 19;
/// A box row blanked, from column 0.
pub(crate) const BOX_COLS: usize = 20;
const MORE: char = '\u{25BC}';
pub(crate) const CURSOR: char = '\u{25B6}';
/// Ticks a letter when a `say` names no speed (ldh-interp say.rs).
const DEFAULT_TICKS: u8 = 2;
/// The bytes past the sites' states: the step's own copy of the state it
/// runs and its pointers (ldh-gb textwait.asm ▸ the scratch block).
const SCRATCH: u16 = 34;

/// Whether `value` is a built-in wait's result, a `Choice`, kept.
pub(crate) fn kept_choice(value: &ast::Expr) -> bool {
    matches!(&value.kind, ExprKind::Await(w) if !matches!(**w, ast::Wait::Task(_)))
}

/// Places each site's state, and the step's scratch block before them, as
/// one symbol `wTextWaits` from `end`; returns the new end.
pub(crate) fn place(
    waits: &mut [TextWait],
    profile: &Profile,
    symbols: &mut Vec<Symbol>,
    end: u16,
) -> Result<u16, LowerError> {
    if waits.is_empty() {
        return Ok(end);
    }
    let latches = waits.iter().filter(|w| stored_say(w).is_some()).count() as u16;
    let bytes = SCRATCH + TEXT_WAIT_STATE * waits.len() as u16 + 2 * latches;
    // One side of WRAM's second 4 KB, as the queue keeps (glyphs.rs).
    let half = profile.wram.start() + profile.wram.len() / 2;
    let mut at = u32::from(end);
    if at < u32::from(half) && at + u32::from(bytes) > u32::from(half) {
        at = u32::from(half);
    }
    let new_end = at + u32::from(bytes);
    if new_end + u32::from(profile.stack_bytes) > u32::from(profile.wram.end()) + 1 {
        return Err(LowerError::Unsupported {
            what: "a program whose state, write queue and text waits overrun WRAM".into(),
            at: String::new(),
        });
    }
    let at = at as u16;
    symbols.push(Symbol {
        name: "wTextWaits".into(),
        address: at,
        bytes,
    });
    let mut latch = at + SCRATCH + TEXT_WAIT_STATE * waits.len() as u16;
    for (i, w) in waits.iter_mut().enumerate() {
        w.state = at + SCRATCH + TEXT_WAIT_STATE * i as u16;
        if let TextWaitRun::Say(SayWait {
            stored: Some(st), ..
        }) = &mut w.run
        {
            st.latch = latch;
            latch += 2;
        }
    }
    Ok(new_end as u16)
}

fn stored_say(w: &TextWait) -> Option<&StoredSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.stored.as_ref(),
        TextWaitRun::Menu(_) => None,
    }
}

/// A menu's or a box's run of glyphs before it is a literal: from a cell
/// (column, row) on a layer.
pub(crate) struct Run {
    pub layer: Layer,
    pub col: i64,
    pub row: i64,
    pub glyphs: Vec<char>,
}

impl Lower<'_> {
    /// `await w` of a built-in wait.
    pub(crate) fn await_builtin(&mut self, o: &Origin, w: &ast::Wait) -> Result<(), LowerError> {
        if self.routine.is_some() {
            return Err(self.unsupported("an `await` in a proc or fn", o));
        }
        if self.item.is_some() {
            return Err(self.unsupported("an `await` in a `for` body", o));
        }
        if let ScriptOwner::Kind(k) = self.owner
            && self.statics.pooled[k]
        {
            return Err(self.unsupported(
                "a built-in `await` in a pooled kind's code (a state per slot is not built)",
                o,
            ));
        }
        let run = match w {
            ast::Wait::Fade { direction, frames } => {
                return self.await_fade(o, *direction, frames);
            }
            ast::Wait::Say { text, speed } => {
                TextWaitRun::Say(self.say_wait(o, text, speed.as_ref(), None)?)
            }
            ast::Wait::Dialog { text, choice } => {
                TextWaitRun::Say(self.say_wait(o, text, None, choice.as_ref())?)
            }
            ast::Wait::Menu(m) => TextWaitRun::Menu(self.menu_wait(o, m)?),
            ast::Wait::Task(_) => return Err(LowerError::Internal("a task's await".into())),
        };
        let allow_tear = self.allow_tear("say, dialog or menu", o)?;
        let site = self.literals.waits.len();
        self.literals.waits.push(TextWait {
            state: 0,
            allow_tear,
            run,
        });
        self.op(o, Op::TextWaitStart(site));
        self.waited(false);
        let step = self.new_block(o);
        self.finish(o, Term::Goto(step));
        self.enter(step);
        let done = self.temp_of(Scalar::U8, o)?;
        self.op(
            o,
            Op::TextWaitStep {
                site,
                done: done.clone(),
            },
        );
        let (after, again) = (self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Truthy(done),
                then: after,
                otherwise: again,
            },
        );
        self.enter(again);
        self.finish(o, Term::Yield { resume: step });
        self.waited(false);
        self.enter(after);
        Ok(())
    }

    /// `let c = await menu …` or `place = await menu …` (and a dialog's
    /// choice): the wait, then its `Choice` from the site's state into the
    /// local or the place, as a union's leaves (unions.rs).
    pub(crate) fn keep_choice(&mut self, o: &Origin, s: &ast::Stmt) -> Result<(), LowerError> {
        let (ast::StmtKind::Let { value, .. } | ast::StmtKind::Assign { value, .. }) = &s.kind
        else {
            return Err(LowerError::Internal("a kept `Choice` of no `let`".into()));
        };
        let ExprKind::Await(w) = &value.kind else {
            return Err(LowerError::Internal("a kept `Choice` of no wait".into()));
        };
        self.await_builtin(o, w)?;
        let site = self.literals.waits.len() - 1;
        let (tag, index) = (self.temp_of(Scalar::U8, o)?, self.temp_of(Scalar::U8, o)?);
        self.op(
            o,
            Op::TextWaitResult {
                site,
                tag: tag.clone(),
                index: index.clone(),
            },
        );
        let dst = match &s.kind {
            ast::StmtKind::Let { binder, .. } if !self.framed() => {
                self.local_parts.insert(binder.slot.0, vec![tag, index]);
                return Ok(());
            }
            ast::StmtKind::Let { binder, .. } => self.frame_local(binder.slot, o)?,
            ast::StmtKind::Assign { place, .. } => self.place_parts(place)?,
            _ => unreachable!("matched above"),
        };
        for (d, s) in dst.into_iter().zip([tag, index]) {
            self.op(o, Op::Copy { dst: d, src: s });
        }
        Ok(())
    }

    /// The message box the code's scenes declare, as (rows, first row):
    /// the same in each, or refused by name.
    fn message_box(&self, o: &Origin) -> Result<(u8, u8), LowerError> {
        let scenes = self.run_scenes.clone().unwrap_or_default();
        let mut found = None;
        for s in scenes {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let b = d.settings.iter().find_map(|x| match *x {
                SceneSetting::Messages { rows, at_row, .. } => Some((rows, at_row)),
                _ => None,
            });
            let Some(b) = b else {
                return Err(self.unsupported(
                    "a `say` or `dialog` in code that runs in a scene with no message box",
                    o,
                ));
            };
            if found.is_some_and(|f| f != b) {
                return Err(self.unsupported(
                    "a `say` or `dialog` in code that runs in scenes whose message boxes differ",
                    o,
                ));
            }
            found = Some(b);
        }
        found.ok_or_else(|| self.unsupported("a `say` or `dialog` in no scene", o))
    }

    /// A run's cell address, and its glyphs' literal.
    pub(crate) fn run_lit(
        &mut self,
        o: &Origin,
        part: usize,
        run: Run,
    ) -> Result<(u16, usize), LowerError> {
        let address = self.run_address(o, &run)?;
        let lit = self.literals.index(*o, part, run.glyphs);
        Ok((address, lit))
    }

    /// A run's first cell's address. A run that crosses a map row where
    /// the window places its row apart is refused, since the queue would
    /// split it at another page than the interpreter's.
    pub(crate) fn run_address(&self, o: &Origin, run: &Run) -> Result<u16, LowerError> {
        if run.glyphs.len() > usize::from(MAX_TEXT) {
            return Err(self.unsupported(
                "a say, dialog or menu write of more than 128 glyphs (the drain's copier)",
                o,
            ));
        }
        let width = i64::from(self.m.profile().maps.width_tiles);
        match run.layer {
            Layer::Fixed => {
                if self.fixed_moved() && run.col + run.glyphs.len() as i64 > width {
                    return Err(self.unsupported(
                        "a say, dialog or menu write running past a box row's last column",
                        o,
                    ));
                }
                self.fixed_run(run.col, run.row, run.glyphs.len(), o)
            }
            Layer::Bg => u16::try_from(run.col)
                .ok()
                .zip(u16::try_from(run.row).ok())
                .and_then(|(c, r)| self.m.profile().maps.cell_address(0, c, r))
                .ok_or_else(|| self.unsupported("a menu outside the map", o)),
        }
    }

    /// A text the step shows: a literal, or a template of literal pieces
    /// only; anything else is refused by name.
    pub(crate) fn shown_glyphs(&self, e: &ast::Expr, o: &Origin) -> Result<Vec<char>, LowerError> {
        let chars = |g: &ast::Glyphs| -> Result<Vec<char>, LowerError> {
            g.0.iter()
                .map(|g| match g {
                    Glyph::Char(c) => Ok(*c),
                    Glyph::Named(_) => Err(self.unsupported("a named glyph (`\\g{…}`)", o)),
                })
                .collect()
        };
        match &e.kind {
            ExprKind::Text(g) => chars(g),
            ExprKind::Template(parts) => {
                let mut out = Vec::new();
                for p in parts {
                    match p {
                        TemplatePart::Text(g) => out.extend(chars(g)?),
                        TemplatePart::Hole { .. } => {
                            return Err(self.unsupported(
                                "a say, dialog or menu text with holes (wrapped and drawn at compile time)",
                                o,
                            ));
                        }
                    }
                }
                Ok(out)
            }
            _ => Err(self.unsupported(
                "a say, dialog or menu text that is not a literal (a stored text)",
                o,
            )),
        }
    }

    pub(crate) fn constant(
        &self,
        e: &ast::Expr,
        what: &str,
        o: &Origin,
    ) -> Result<i64, LowerError> {
        fold(self.m.p, e)
            .filter(|v| v.ty().frac() == 0)
            .map(|v| v.raw())
            .ok_or_else(|| self.unsupported(&format!("a {what} not known at compile time"), o))
    }

    /// A `say` (`choice` None) or `dialog`, as ldh-interp say.rs ▸
    /// say_run reads it at the `await`.
    fn say_wait(
        &mut self,
        o: &Origin,
        text: &ast::Expr,
        speed: Option<&Speed>,
        choice: Option<&ast::Expr>,
    ) -> Result<SayWait, LowerError> {
        let (rows, at_row) = self.message_box(o)?;
        let every = match speed {
            None => DEFAULT_TICKS,
            Some(Speed::Max) => 0,
            Some(Speed::Frames(e)) => {
                let n = self.constant(e, "`say … speed`", o)?;
                if n <= 0 {
                    0
                } else {
                    u8::try_from(n).map_err(|_| {
                        self.unsupported("a `say … speed` past 255 ticks a letter", o)
                    })?
                }
            }
        };
        // A stored text's pages are chosen by its descriptor at the
        // `await` (stored_says.rs).
        let stored = match choice {
            None => self.stored_say(text, rows, at_row, o)?,
            Some(_) => None,
        };
        let glyphs = match stored {
            Some(_) => Vec::new(),
            None => self.shown_glyphs(text, o)?,
        };
        let cells = self.m.profile().maps.width_tiles as usize
            * self.m.profile().maps.height_tiles as usize;
        if glyphs.len() > cells {
            return Err(self.unsupported(
                "a say longer than the map's cells (the interpreter stops it)",
                o,
            ));
        }
        let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, |_| 8, ROW_GLYPHS * 8)
            .into_iter()
            .map(|l| glyphs[l.start..l.end].to_vec())
            .collect();
        let rows_n = usize::from(rows.max(1));
        let mut pages: Vec<Vec<Vec<char>>> = lines.chunks(rows_n).map(<[_]>::to_vec).collect();
        let last_row = i64::from(at_row) + rows_n as i64 - 1;
        let mut part = 1000;
        let mut next = || {
            part += 1;
            part
        };
        let choice = match choice {
            None => None,
            Some(c) => {
                let ExprKind::Array(items) = &c.kind else {
                    return Err(self.unsupported("a dialog choice other than a list literal", o));
                };
                let mut options = Vec::with_capacity(items.len());
                for i in items {
                    options.push(self.shown_glyphs(i, o)?);
                }
                if pages.last().is_some_and(|p| p.len() == rows_n) {
                    pages.push(Vec::new());
                }
                Some(options)
            }
        };
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        let blank = self.literals.index(*o, next(), vec![' '; BOX_COLS]);
        let mut row_cells = Vec::new();
        for r in 0..i64::from(rows) {
            row_cells.push(self.fixed_cell(0, i64::from(at_row) + r, o)?);
        }
        let more = self.run_lit(
            o,
            next(),
            Run {
                layer: Layer::Fixed,
                col: MORE_COL,
                row: last_row,
                glyphs: vec![MORE],
            },
        )?;
        let mut laid = Vec::with_capacity(pages.len());
        for page in pages {
            let mut ls = Vec::with_capacity(page.len());
            for (i, line) in page.into_iter().enumerate() {
                ls.push(self.run_lit(
                    o,
                    next(),
                    Run {
                        layer: Layer::Fixed,
                        col: TEXT_COL,
                        row: i64::from(at_row) + i as i64,
                        glyphs: line,
                    },
                )?);
            }
            laid.push(ls);
        }
        let choice = match choice {
            None => None,
            Some(options) => {
                // ldh-interp menu.rs ▸ MenuRun::choice: across the box's
                // last row from column 1, on the fixed layer, starting on
                // the first; its row each item's cursor cell and glyphs,
                // one blank cell between items.
                let cursor = (!options.is_empty()).then_some(0usize);
                let mut row = Vec::new();
                let mut cells = Vec::new();
                let mut col = TEXT_COL;
                for (i, item) in options.iter().enumerate() {
                    if i > 0 {
                        row.push(' ');
                    }
                    row.push(if cursor == Some(i) { CURSOR } else { ' ' });
                    row.extend_from_slice(item);
                    cells.push(self.fixed_cell(col, last_row, o)?);
                    col += item.len() as i64 + 2;
                }
                let (cell, lit) = self.run_lit(
                    o,
                    next(),
                    Run {
                        layer: Layer::Fixed,
                        col: TEXT_COL,
                        row: last_row,
                        glyphs: row,
                    },
                )?;
                let mark = self.literals.index(*o, next(), vec![CURSOR]);
                let space = self.literals.index(*o, next(), vec![' ']);
                let n = options.len();
                Some((
                    cell,
                    lit,
                    MenuWait {
                        cells,
                        enabled: vec![true; n],
                        start: cursor.map(|c| c as u8),
                        wrap: false,
                        across: true,
                        cursor: Some((mark, space)),
                        writes: Vec::new(),
                    },
                ))
            }
        };
        Ok(SayWait {
            every,
            rows: row_cells,
            blank,
            more,
            pages: laid,
            choice,
            stored,
        })
    }
}
