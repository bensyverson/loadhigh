//! `await menu` at compile time (patterns.md Errata 111): what ldh-interp
//! menu.rs ▸ menu_run reads at the `await` (the items, their cells, the
//! first cursor and the disabled items) and its first drawing (▸ writes),
//! for the step in ldh-gb textwait.asm. Split from text_waits.rs.

use ldh_ir::ast::{self, Axis, Layer, Menu, MenuOption, MenuSource, Origin, SceneSetting};
use ldh_ir::lir::MenuWait;

use crate::LowerError;
use crate::code::Lower;
use crate::text_waits::{BOX_COLS, CURSOR, Run};

impl Lower<'_> {
    /// A `menu`, as ldh-interp menu.rs ▸ menu_run reads it at the
    /// `await`, and its first drawing (▸ writes).
    pub(crate) fn menu_wait(&mut self, o: &Origin, m: &Menu) -> Result<MenuWait, LowerError> {
        let es = match &m.source {
            MenuSource::Items(es) => es,
            MenuSource::Targets(arr) => return self.targets_wait(o, m, arr),
        };
        let mut items = Vec::with_capacity(es.len());
        for e in es {
            items.push(self.shown_glyphs(e, o)?);
        }
        if items.len() > usize::from(u8::MAX) {
            return Err(self.unsupported("a menu of more than 255 items", o));
        }
        let layer = self.text_layer_here(o)?;
        let boxed = self.box_rows_here(o)?;
        let (mut x, mut y) = (1, boxed.start);
        if boxed.is_empty() {
            (x, y) = (0, 0);
        }
        let mut enabled = vec![true; items.len()];
        let (mut wrap, mut across, mut glyph, mut start) = (false, false, true, 0);
        let mut computed = 0;
        for opt in &m.options {
            match opt {
                MenuOption::At { x: ex, y: ey } => {
                    x = self.constant(ex, "menu's `at`", o)?;
                    y = self.constant(ey, "menu's `at`", o)?;
                }
                MenuOption::Wrap => wrap = true,
                MenuOption::Axis(a) => across = *a == Axis::Horizontal,
                MenuOption::Disabled(ds) => {
                    for d in ds {
                        // One known only at the `await`: this site's value
                        // (picked_waits.rs ▸ await_picked).
                        let i = match &self.literals.disabled {
                            Some(vs) if !self.known(d) => {
                                let v = vs.get(computed).copied();
                                computed += 1;
                                v.ok_or_else(|| {
                                    LowerError::Internal("a menu site's disabled values".into())
                                })?
                            }
                            _ => self.constant(d, "menu's `disabled` item", o)?,
                        };
                        if let Some(slot) = usize::try_from(i).ok().and_then(|i| enabled.get_mut(i))
                        {
                            *slot = false;
                        }
                    }
                }
                MenuOption::Cursor(_) => glyph = false,
                // One known only at the `await`: this site's value
                // (picked_waits.rs ▸ await_picked).
                MenuOption::Start(e) => {
                    start = match self.literals.start {
                        Some(s) => s,
                        None => self.constant(e, "menu's `start`", o)?,
                    };
                }
            }
        }
        let n = items.len();
        let first = usize::try_from(start).unwrap_or(0);
        let cursor = (first..n).chain(0..first.min(n)).find(|&k| enabled[k]);
        let cell = |i: usize| -> (i64, i64) {
            if across {
                let before: usize = items[..i].iter().map(|t| t.len() + 2).sum();
                (x + before as i64, y)
            } else {
                (x, y + i as i64)
            }
        };
        let mark = |i: usize| {
            if glyph && cursor == Some(i) {
                CURSOR
            } else {
                ' '
            }
        };
        // ldh-interp menu.rs ▸ writes: each item at its cell, and each box
        // row an item takes written whole, blank but for its items, after.
        let mut runs: Vec<Run> = Vec::new();
        let mut whole: Vec<(i64, Vec<char>)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let (c, r) = cell(i);
            let mut g = vec![mark(i)];
            g.extend_from_slice(item);
            if across && i + 1 < n {
                g.push(' ');
            }
            let Some(from) = usize::try_from(c).ok().filter(|_| boxed.contains(&r)) else {
                runs.push(Run {
                    layer,
                    col: c,
                    row: r,
                    glyphs: g,
                });
                continue;
            };
            let k = match whole.iter().position(|(row, _)| *row == r) {
                Some(k) => k,
                None => {
                    whole.push((r, vec![' '; BOX_COLS]));
                    whole.len() - 1
                }
            };
            let line = &mut whole[k].1;
            if line.len() < from + g.len() {
                line.resize(from + g.len(), ' ');
            }
            line[from..from + g.len()].copy_from_slice(&g);
        }
        runs.extend(whole.into_iter().map(|(r, glyphs)| Run {
            layer,
            col: 0,
            row: r,
            glyphs,
        }));
        let mut part = 2000;
        let mut writes = Vec::with_capacity(runs.len());
        for run in runs {
            part += 1;
            writes.push(self.run_lit(o, part, run)?);
        }
        let mut cells = Vec::with_capacity(n);
        for i in 0..n {
            let (col, row) = cell(i);
            // A cursor move writes one glyph at a cell.
            let run = Run {
                layer,
                col,
                row,
                glyphs: vec![' '],
            };
            cells.push(self.run_address(o, &run)?);
        }
        let cursor_lits = if glyph {
            let m = self.literals.index(*o, part + 1, vec![CURSOR]);
            let b = self.literals.index(*o, part + 2, vec![' ']);
            Some((m, b))
        } else {
            None
        };
        Ok(MenuWait {
            cells,
            enabled,
            start: cursor.map(|c| c as u8),
            wrap,
            across,
            cursor: cursor_lits,
            writes,
            targets: None,
        })
    }

    /// The layer a text without `on` takes in the scenes the code runs
    /// in: the same in each, or refused by name.
    pub(crate) fn text_layer_here(&self, o: &Origin) -> Result<Layer, LowerError> {
        let mut found = None;
        for s in self.run_scenes.clone().unwrap_or_default() {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let l = ast::default_text_layer(&d.settings);
            if found.is_some_and(|f| f != l) {
                return Err(self.unsupported(
                    "a menu in code that runs in scenes whose text layers differ",
                    o,
                ));
            }
            found = Some(l);
        }
        Ok(found.unwrap_or(Layer::Bg))
    }

    /// The message box's rows in the scenes the code runs in, or none.
    pub(crate) fn box_rows_here(&self, o: &Origin) -> Result<std::ops::Range<i64>, LowerError> {
        let mut found = None;
        for s in self.run_scenes.clone().unwrap_or_default() {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let b = d
                .settings
                .iter()
                .find_map(|x| match *x {
                    SceneSetting::Messages { at_row, rows, .. } => {
                        let top = i64::from(at_row);
                        Some(top..top + i64::from(rows))
                    }
                    _ => None,
                })
                .unwrap_or(0..0);
            if found.as_ref().is_some_and(|f| *f != b) {
                return Err(self.unsupported(
                    "a menu in code that runs in scenes whose message boxes differ",
                    o,
                ));
            }
            found = Some(b);
        }
        Ok(found.unwrap_or(0..0))
    }
}
