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
//! text_menus.rs). A say's text known only at the `await` is wrapped
//! there instead, by the ROM (dyn_says.rs). A `messages` box down to the screen's last row shows
//! through the window from line 8Y (patterns.md Errata 112), so the fixed
//! layer's cells are placed in the window's map accordingly
//! ([`Lower::fixed_cell`]).

use ldh_ir::ast::{self, ExprKind, Glyph, Layer, Origin, SceneSetting, TemplatePart};
use ldh_ir::lir::{
    Cond, MenuWait, Op, Operand, ScriptOwner, StoredSay, Symbol, TEXT_WAIT_STATE, Term, TextWait,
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
pub(crate) const MORE_COL: i64 = 19;
/// A box row blanked, from column 0.
pub(crate) const BOX_COLS: usize = 20;
pub(crate) const MORE: char = ldh_ir::lir::MORE_GLYPH;
pub(crate) const CURSOR: char = ldh_ir::lir::CURSOR_GLYPH;
/// Ticks a letter when a `say` names no speed (ldh-interp say.rs).
pub(crate) const DEFAULT_TICKS: u8 = 2;
/// The bytes past the sites' states: the step's own copy of the state it
/// runs and its pointers (ldh-gb textwait.asm ▸ the scratch block).
const SCRATCH: u16 = 40;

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
    let trails = crate::dyn_says::trails(waits);
    let dyn_bytes: u16 = trails.iter().map(|t| t.bytes()).sum();
    // A say in a variable font types through one line buffer (ldh-gb
    // textvar.asm ▸ wVarType), the block's last bytes
    // (ldh_ir::lir::var_type_address), so the targets blocks go before them.
    let var_bytes = if waits
        .iter()
        .any(|w| matches!(w.run, TextWaitRun::VarSay(_)))
    {
        ldh_ir::lir::VAR_TYPE_BYTES
    } else {
        0
    };
    // A `menu targets` builds its descriptor in a block of its own when
    // it opens (text_targets.rs), after the rest but the typer's buffer.
    let target_bytes: u16 = waits.iter().filter_map(targets_bytes).sum();
    let bytes = SCRATCH
        + TEXT_WAIT_STATE * waits.len() as u16
        + 2 * latches
        + dyn_bytes
        + var_bytes
        + target_bytes;
    // One side of WRAM's second 4 KB, as the queue keeps (glyphs.rs).
    let half = profile.wram.start() + profile.wram.len() / 2;
    let at = crate::statics::off_half(u32::from(end), u32::from(bytes), half);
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
    let dynamic = latch + 2 * latches;
    let placed = crate::dyn_says::place_trails(&trails, dynamic);
    let mut block = at + bytes - var_bytes - target_bytes;
    for (i, w) in waits.iter_mut().enumerate() {
        w.state = at + SCRATCH + TEXT_WAIT_STATE * i as u16;
        if let Some(n) = targets_bytes(w)
            && let TextWaitRun::Menu(MenuWait {
                targets: Some(t), ..
            }) = &mut w.run
        {
            t.block = block;
            block += n;
        }
        if let TextWaitRun::Say(say) = &mut w.run {
            if let Some(st) = &mut say.stored {
                st.latch = latch;
                latch += 2;
            }
            if let Some(d) = &mut say.dynamic {
                crate::dyn_says::assign(d, &trails, &placed)?;
            }
        }
    }
    Ok(new_end as u16)
}

/// A `menu targets` site's block's bytes.
fn targets_bytes(w: &TextWait) -> Option<u16> {
    match &w.run {
        TextWaitRun::Menu(m) => m.targets.as_ref().map(|t| t.bytes(m.across)),
        _ => None,
    }
}

fn stored_say(w: &TextWait) -> Option<&StoredSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.stored.as_ref(),
        TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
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
        self.await_kept(o, w, false).map(|_| ())
    }

    /// `await w` of a built-in wait, and when `keep`, its `Choice`'s tag
    /// and index in temporaries after it. A dialog's or menu's texts
    /// picked by an index are a site per value (picked_waits.rs).
    fn await_kept(
        &mut self,
        o: &Origin,
        w: &ast::Wait,
        keep: bool,
    ) -> Result<Option<(Operand, Operand)>, LowerError> {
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
        if let ast::Wait::Fade { direction, frames } = w {
            self.await_fade(o, *direction, frames)?;
            return Ok(None);
        }
        let (pick, start) = (self.picker(o, w), self.run_time_start(w));
        let disabled = self.run_time_disabled(w);
        if pick.is_some() || start.is_some() || disabled.is_some() {
            return self.await_picked(o, w, pick, start, disabled, keep);
        }
        let site = self.wait_site(o, w)?;
        self.wait_steps(o, site)?;
        Ok(match keep {
            true => Some(self.wait_result(o, site)?),
            false => None,
        })
    }

    /// A built-in wait's site, other than a fade: its run, with the ops
    /// that start it.
    pub(crate) fn wait_site(&mut self, o: &Origin, w: &ast::Wait) -> Result<usize, LowerError> {
        let mut format = None;
        let run = match w {
            ast::Wait::Fade { .. } => return Err(LowerError::Internal("a fade's site".into())),
            // In the box's font (04 §7 ▸ Fonts in text), a dialog's
            // choice too, as the interpreter's say.rs draws it.
            // A box in a variable font types into its owned tiles
            // (var_says.rs); a dialog's choice there is not built.
            ast::Wait::Say { text, speed } if let Some(f) = self.var_box(o)? => {
                TextWaitRun::VarSay(self.var_say_wait(o, f, text, speed.as_ref())?)
            }
            ast::Wait::Dialog { text, choice } if let Some(f) = self.var_box(o)? => {
                if choice.is_some() {
                    return Err(self
                        .unsupported("a dialog's choice in a message box in a variable font", o));
                }
                TextWaitRun::VarSay(self.var_say_wait(o, f, text, None)?)
            }
            ast::Wait::Say { text, speed } => {
                let font = self.box_font(o)?;
                let (say, f) = self.in_font(font, |l| l.say_wait(o, text, speed.as_ref(), None))?;
                format = f;
                TextWaitRun::Say(say)
            }
            ast::Wait::Dialog { text, choice } => {
                let font = self.box_font(o)?;
                let (say, f) =
                    self.in_font(font, |l| l.say_wait(o, text, None, choice.as_ref()))?;
                format = f;
                TextWaitRun::Say(say)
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
        if let Some(pieces) = format {
            self.op(o, Op::TextWaitFormat { site, pieces });
        }
        self.op(o, Op::TextWaitStart(site));
        Ok(site)
    }

    /// Site `site`'s steps, a tick each, until it ends.
    pub(crate) fn wait_steps(&mut self, o: &Origin, site: usize) -> Result<(), LowerError> {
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
        let (tag, index) = self
            .await_kept(o, w, true)?
            .ok_or_else(|| LowerError::Internal("a kept `Choice` of a fade".into()))?;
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

    /// Site `site`'s `Choice`, its tag and index, into temporaries.
    pub(crate) fn wait_result(
        &mut self,
        o: &Origin,
        site: usize,
    ) -> Result<(Operand, Operand), LowerError> {
        let (tag, index) = (self.temp_of(Scalar::U8, o)?, self.temp_of(Scalar::U8, o)?);
        self.op(
            o,
            Op::TextWaitResult {
                site,
                tag: tag.clone(),
                index: index.clone(),
            },
        );
        Ok((tag, index))
    }

    /// The font of the message box the code's scenes declare, as a font of
    /// the literals (text.rs ▸ text_font): the same in each, or refused by
    /// name; a scene with no box is [`Lower::message_box`]'s to refuse.
    fn box_font(&mut self, o: &Origin) -> Result<usize, LowerError> {
        let font = self.box_font_id(o)?;
        self.text_font(font, o)
    }

    /// The font the message box of the code's scenes declares: the same
    /// in each, or refused by name.
    pub(crate) fn box_font_id(&self, o: &Origin) -> Result<Option<ast::AssetId>, LowerError> {
        let scenes = self.run_scenes.clone().unwrap_or_default();
        let mut found: Option<Option<ast::AssetId>> = None;
        for s in scenes {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let Some(f) = d.settings.iter().find_map(|x| match *x {
                SceneSetting::Messages { font, .. } => Some(font),
                _ => None,
            }) else {
                continue;
            };
            if found.is_some_and(|g| g != f) {
                return Err(self.unsupported(
                    "a `say` or `dialog` in code that runs in scenes whose boxes' fonts differ",
                    o,
                ));
            }
            found = Some(f);
        }
        Ok(found.flatten())
    }

    /// The message box the code's scenes declare, as (rows, first row):
    /// the same in each, or refused by name.
    pub(crate) fn message_box(&self, o: &Origin) -> Result<(u8, u8), LowerError> {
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
                                "a dialog choice or menu item with holes (its row is laid out at compile time)",
                                o,
                            ));
                        }
                    }
                }
                Ok(out)
            }
            _ => match crate::picked_waits::picked_text(self.m.p, e, self.literals.pick) {
                Some(t) if matches!(t.kind, ExprKind::Text(_) | ExprKind::Template(_)) => {
                    self.shown_glyphs(t, o)
                }
                _ => Err(self.unsupported(
                    "a say, dialog or menu text that is not a literal (a stored text)",
                    o,
                )),
            },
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
}
