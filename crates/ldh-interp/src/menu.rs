//! `await menu [items…]` and a `dialog`'s choice (04 §9; 05 ▸ Menus): a
//! cursor over texts, giving the built-in `Choice`, `.Pick(i)` or `.Back`.
//!
//! The layout and the keys (question 497): the items are drawn in the
//! game font on the layer a `text` without `on` takes, from `at (x, y)`,
//! or from column 1 of the message box's first row, or (0, 0) with no box.
//! Down the screen one an item (`axis vertical`, the default), each item's
//! cell x holding the cursor and its glyphs from x + 1; across it for
//! `axis horizontal`, the items one cell apart. The cursor is ▶ (U+25B6,
//! 09 ▸ Fonts), or nothing drawn when `cursor NAME` names a sprite, which
//! the record does not compare. It starts on `start i`, or 0, moved on to
//! the next enabled item, and skips `disabled` ones. In each later tick: A
//! picks the item under the cursor, else B backs out, else Down (Right
//! across) moves to the next enabled item and Up (Left) to the previous,
//! past an end only with `wrap`. What was drawn stays drawn.
//!
//! `menu targets arr` (question 596) is the menu of the names of `arr`'s
//! entries whose `hp` is above 0, in index order, the down ones left out;
//! its `.Pick(i)` is the entry's index in `arr`, and its `start` and
//! `disabled` name `arr`'s indexes.
//!
//! Before drawing, a menu blanks each row of the message box its items
//! take, so a say's leftover letters never stand beside them (rulings ▸
//! Eighty-seventh round 3): such a row is written whole, 20 cells from
//! column 0, blank but for its items, one write for the row.
//!
//! The drawing keeps to a share of the write budget, as a say's does
//! (say.rs ▸ Share), so it never tears the tick's group: its writes go in
//! order while they fit, the rest in the ticks after, and its keys wait
//! until the tick after its last write lands, which behind a backlog is
//! later than the tick after it is queued (question 546 (a), rulings ▸
//! Eighty-eighth round 15). A cursor move's two writes keep to the share
//! too, and the keys wait for them the same way. A write that does not
//! fit even a tick with nothing else queued goes in alone, for the queue
//! to judge.

use std::ops::Range;

use ldh_ir::Button;
use ldh_ir::ast::{Axis, Expr, Layer, Menu, MenuOption, MenuSource, SceneSetting, Type};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::say::BOX_COLS;
use crate::share::Share;
use crate::trail::Env;
use crate::value::{MISTYPED, Val};
use crate::waits::{Step, back, pick};

const CURSOR: char = '\u{25B6}';

/// A menu in progress.
pub(crate) struct MenuRun {
    items: Vec<Vec<char>>,
    enabled: Vec<bool>,
    cursor: Option<usize>,
    wrap: bool,
    across: bool,
    /// Whether ▶ is drawn (no `cursor NAME`).
    glyph: bool,
    /// Whether its items are on the screen already (a `dialog`'s choice,
    /// which its say draws within its share of the budget).
    drawn: bool,
    layer: Layer,
    x: i64,
    y: i64,
    /// The rows of the scene's message box, blanked where the items take
    /// them; empty with no box.
    boxed: Range<i64>,
    /// The writes not yet queued, in order (the first drawing's, then a
    /// cursor move's): each from its cell, `(col, row, glyphs)`.
    pending: Vec<(i64, i64, Vec<char>)>,
    /// The queue group its latest write joined (queue.rs ▸
    /// Queue::open_group), which must land before a key is taken.
    last: Option<u64>,
    /// A `targets` menu's entries' indexes in its array, an item each.
    indexes: Option<Vec<usize>>,
    /// Its font, as its cells keep it: the game font's None, but for a
    /// `dialog`'s choice, which draws in the box's (04 §7 ▸ Fonts in text).
    font: Option<ldh_ir::ast::AssetId>,
}

impl<'a> Exec<'_, 'a> {
    /// The menu `m`, its items rendered and its options read now.
    pub(crate) fn menu_run(
        &mut self,
        m: &'a Menu,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<MenuRun> {
        let (items, indexes) = match &m.source {
            MenuSource::Items(es) => {
                let mut items = Vec::with_capacity(es.len());
                for e in es {
                    items.push(self.glyphs(e, env, base)?);
                }
                (items, None)
            }
            MenuSource::Targets(arr) => {
                let (items, indexes) = self.targets(arr, env, base, at)?;
                (items, Some(indexes))
            }
        };
        // An index `start` or `disabled` names: a targets menu's names
        // its array's entry, whose item may not be shown.
        let item_of = |i: i64| -> Option<usize> {
            let i = usize::try_from(i).ok()?;
            match &indexes {
                Some(ix) => ix.iter().position(|&k| k == i),
                None => Some(i),
            }
        };
        let boxed = self.box_rows();
        let (mut x, mut y) = (1, boxed.start);
        if boxed.is_empty() {
            (x, y) = (0, 0);
        }
        let mut run = MenuRun::new(items, self.text_layer(), (x, y));
        run.boxed = boxed;
        let mut start = 0;
        for o in &m.options {
            match o {
                MenuOption::At { x: ex, y: ey } => {
                    x = self.value(ex, env, base)?.int(at)?;
                    y = self.value(ey, env, base)?.int(at)?;
                }
                MenuOption::Wrap => run.wrap = true,
                MenuOption::Axis(a) => run.across = *a == Axis::Horizontal,
                MenuOption::Disabled(es) => {
                    for e in es {
                        let i = self.value(e, env, base)?.int(at)?;
                        if let Some(slot) = item_of(i).and_then(|i| run.enabled.get_mut(i)) {
                            *slot = false;
                        }
                    }
                }
                MenuOption::Cursor(_) => run.glyph = false,
                MenuOption::Start(e) => start = self.value(e, env, base)?.int(at)?,
            }
        }
        (run.x, run.y) = (x, y);
        // A targets menu starting on a down entry starts on the next one
        // shown.
        let first = match &indexes {
            Some(ix) => {
                let s = usize::try_from(start).unwrap_or(0);
                ix.iter().position(|&k| k >= s).unwrap_or(0)
            }
            None => usize::try_from(start).unwrap_or(0),
        };
        run.cursor = run.first_from(first);
        run.indexes = indexes;
        Ok(run)
    }

    /// A `targets` menu's items: the `name` of each entry of `arr` whose
    /// `hp` is above 0, shown now, and each one's index in `arr`.
    fn targets(
        &mut self,
        arr: &'a Expr,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<(Vec<Vec<char>>, Vec<usize>)> {
        let mistyped = || Unsupported::new(MISTYPED, at);
        let Type::Array(elem, _) = &arr.ty else {
            return Err(mistyped().into());
        };
        let Type::Record(id) = &**elem else {
            return Err(mistyped().into());
        };
        let fields = &self.model.typed.records[id.index()].fields;
        let field = |name: &str| fields.iter().position(|f| f.name == name);
        let (Some(name), Some(hp)) = (field("name"), field("hp")) else {
            return Err(mistyped().into());
        };
        let Val::Array(entries) = self.value(arr, env, base)? else {
            return Err(mistyped().into());
        };
        let (mut items, mut indexes) = (Vec::new(), Vec::new());
        for (i, entry) in entries.iter().enumerate() {
            let Val::Record(vals) = entry else {
                return Err(mistyped().into());
            };
            if vals.get(hp).ok_or_else(mistyped)?.int(at)? == 0 {
                continue;
            }
            let Some(Val::Text(t)) = vals.get(name) else {
                return Err(mistyped().into());
            };
            items.push(self.render(t, env, at, self.map_cells())?);
            indexes.push(i);
        }
        Ok((items, indexes))
    }

    /// The rows of the scene's message box, or none. A menu with no `at`
    /// is drawn from column 1 of its first row, or the layer's top left.
    fn box_rows(&self) -> Range<i64> {
        let scene = &self.model.typed.scenes[self.world.scene_index];
        scene
            .settings
            .iter()
            .find_map(|s| match *s {
                SceneSetting::Messages { at_row, rows, .. } => {
                    let top = i64::from(at_row);
                    Some(top..top + i64::from(rows))
                }
                _ => None,
            })
            .unwrap_or(0..0)
    }
}

impl MenuRun {
    fn new(items: Vec<Vec<char>>, layer: Layer, (x, y): (i64, i64)) -> Self {
        let enabled = vec![true; items.len()];
        MenuRun {
            items,
            enabled,
            cursor: None,
            wrap: false,
            across: false,
            glyph: true,
            drawn: false,
            layer,
            x,
            y,
            boxed: 0..0,
            pending: Vec::new(),
            last: None,
            indexes: None,
            font: None,
        }
    }

    /// A `dialog`'s options: across the box's last row from `x`, on the
    /// fixed layer, starting on the first (question 498).
    pub(crate) fn choice(
        options: Vec<Vec<char>>,
        x: i64,
        y: i64,
        font: Option<ldh_ir::ast::AssetId>,
    ) -> Self {
        let mut run = MenuRun::new(options, Layer::Fixed, (x, y));
        run.font = font;
        run.across = true;
        run.cursor = run.first_from(0);
        run
    }

    /// The row an across menu draws from its `x`: each item's cursor cell
    /// and glyphs, one blank cell between items.
    pub(crate) fn row(&self) -> Vec<char> {
        let mut g = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                g.push(' ');
            }
            g.push(self.mark(i));
            g.extend_from_slice(item);
        }
        g
    }

    /// The menu with its items already drawn.
    pub(crate) fn drawn(mut self) -> Self {
        self.drawn = true;
        self
    }

    /// The first enabled item at or after `i`, else the first at all.
    fn first_from(&self, i: usize) -> Option<usize> {
        (i..self.items.len())
            .chain(0..i.min(self.items.len()))
            .find(|&k| self.enabled[k])
    }

    /// Item `i`'s cursor cell.
    fn cell(&self, i: usize) -> (i64, i64) {
        if self.across {
            let before: usize = self.items[..i].iter().map(|t| t.len() + 2).sum();
            (self.x + before as i64, self.y)
        } else {
            (self.x, self.y + i as i64)
        }
    }

    fn mark(&self, i: usize) -> char {
        if self.glyph && self.cursor == Some(i) {
            CURSOR
        } else {
            ' '
        }
    }

    /// One tick of the menu: drawn from its first, as far as each tick's
    /// share goes, then answering a key in each tick after its last write
    /// has landed.
    pub(crate) fn step(&mut self, x: &mut Exec<'_, '_>, fresh: bool, at: &str) -> R<Step> {
        if fresh && self.drawn {
            // Its say queued the row in this tick's group.
            self.last = Some(x.world.queue.open_group());
            return Ok(Step::Wait);
        }
        if fresh {
            self.pending = self.writes();
        }
        if fresh || !self.pending.is_empty() {
            self.draw(x, at)?;
            return Ok(Step::Wait);
        }
        if self.last.is_some_and(|g| !x.world.queue.landed(g)) {
            return Ok(Step::Wait);
        }
        let w = &x.world;
        let (next, prev) = if self.across {
            (Button::Right, Button::Left)
        } else {
            (Button::Down, Button::Up)
        };
        if w.pressed(Button::A)
            && let Some(i) = self.cursor
        {
            let i = self.indexes.as_ref().map_or(i, |ix| ix[i]);
            return Ok(Step::Done(pick(i)));
        }
        if w.pressed(Button::B) {
            return Ok(Step::Done(back()));
        }
        let to = if w.pressed(next) {
            self.moved(true)
        } else if w.pressed(prev) {
            self.moved(false)
        } else {
            None
        };
        if let (Some(to), Some(from)) = (to, self.cursor)
            && to != from
        {
            self.cursor = Some(to);
            if self.glyph {
                for i in [from, to] {
                    let (c, r) = self.cell(i);
                    self.pending.push((c, r, vec![self.mark(i)]));
                }
                self.draw(x, at)?;
            }
        }
        Ok(Step::Wait)
    }

    /// The pending writes the tick's share holds, in order.
    fn draw(&mut self, x: &mut Exec<'_, '_>, at: &str) -> R<()> {
        let mut share = Share::new(x);
        let mut done = 0;
        for (c, r, g) in &self.pending {
            if share.fits(x, self.layer, (*c, *r), g.len()) < g.len() && !share.whole() {
                break;
            }
            share.write_on(x, self.layer, (*c, *r), g, self.font, at)?;
            self.last = Some(x.world.queue.open_group());
            done += 1;
        }
        self.pending.drain(..done);
        Ok(())
    }

    /// The menu's first drawing: each item at its cell, and each box row
    /// an item takes written whole, blank but for its items, after them.
    fn writes(&self) -> Vec<(i64, i64, Vec<char>)> {
        let mut out = Vec::new();
        let mut whole: Vec<(i64, Vec<char>)> = Vec::new();
        for i in 0..self.items.len() {
            let (c, r) = self.cell(i);
            let mut g = vec![self.mark(i)];
            g.extend_from_slice(&self.items[i]);
            // Across, the cell between two items is drawn blank.
            if self.across && i + 1 < self.items.len() {
                g.push(' ');
            }
            let Some(from) = usize::try_from(c).ok().filter(|_| self.boxed.contains(&r)) else {
                out.push((c, r, g));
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
        out.extend(whole.into_iter().map(|(r, line)| (0, r, line)));
        out
    }

    /// Where the cursor moves on a key, forward or back: the nearest
    /// enabled item that way, past an end only with `wrap`.
    fn moved(&self, forward: bool) -> Option<usize> {
        let from = self.cursor?;
        let n = self.items.len();
        let order: Vec<usize> = if forward {
            let mut v: Vec<usize> = (from + 1..n).collect();
            if self.wrap {
                v.extend(0..from);
            }
            v
        } else {
            let mut v: Vec<usize> = (0..from).rev().collect();
            if self.wrap {
                v.extend((from + 1..n).rev());
            }
            v
        };
        order.into_iter().find(|&k| self.enabled[k])
    }
}
