//! `await menu targets arr` (04 §9, question 596; leaf FNLNGa): ldh-interp
//! menu.rs ▸ targets reads `arr`'s entries when the menu opens, an item
//! for each whose `hp` is above 0, its `name` shown, the down ones left
//! out. The names are stored texts and the living entries known only
//! then, so the step's descriptor is built in work RAM at the `await`
//! (ldh-gb targets.asm) from what is known here: where the entries lie,
//! and where item k goes. Laid out as text_menus.rs lays out a menu of
//! literal items, the box rows an item takes written whole.

use ldh_ir::ast::{self, Axis, Menu, MenuOption, Origin, Type};
use ldh_ir::lir::{MenuWait, Operand, Targets};

use crate::LowerError;
use crate::code::Lower;
use crate::text_waits::{BOX_COLS, CURSOR, Run};

impl Lower<'_> {
    /// A `menu targets arr`'s site: where `arr`'s entries lie and where
    /// each item goes; its cells and writes are the ROM's to build.
    pub(crate) fn targets_wait(
        &mut self,
        o: &Origin,
        m: &Menu,
        arr: &ast::Expr,
    ) -> Result<MenuWait, LowerError> {
        let (base, stride, count, hp, name) = self.target_entries(o, arr)?;
        let layer = self.text_layer_here(o)?;
        let boxed = self.box_rows_here(o)?;
        let (mut x, mut y) = (1, boxed.start);
        if boxed.is_empty() {
            (x, y) = (0, 0);
        }
        let (mut wrap, mut across, mut glyph) = (false, false, true);
        for opt in &m.options {
            match opt {
                MenuOption::At { x: ex, y: ey } => {
                    x = self.constant(ex, "menu's `at`", o)?;
                    y = self.constant(ey, "menu's `at`", o)?;
                }
                MenuOption::Wrap => wrap = true,
                MenuOption::Axis(a) => across = *a == Axis::Horizontal,
                MenuOption::Cursor(_) => glyph = false,
                MenuOption::Start(_) | MenuOption::Disabled(_) => {
                    return Err(
                        self.unsupported("a `menu targets` with a `start` or `disabled`", o)
                    );
                }
            }
        }
        // Each place is a row's own address (fixed_run places a window
        // row apart where the scene's window does), and a row's cells run
        // on from it. A line takes names up to 128 glyphs from its first
        // (ldh-gb targets.asm), a name that would pass them dropped whole,
        // and one running past the map row's last column, which a menu of
        // literal items is refused for, is not caught: names that long
        // do not fit a menu's row on the screen.
        let col =
            u8::try_from(x).map_err(|_| self.unsupported("a `menu targets` left of the map", o))?;
        let in_box = |row: i64| boxed.contains(&row);
        let rows: Vec<i64> = if across {
            vec![y]
        } else {
            (0..i64::from(count)).map(|k| y + k).collect()
        };
        let whole = rows.first().is_some_and(|&r| in_box(r));
        // Down the box, only as many items as it has rows are drawn: the
        // interpreter stops at the first row past the box where no scene
        // shows one (`fixed_row_undeclared`, a debug check the ROM does
        // not match), so a list with more living entries than rows is
        // that check's, and the ROM leaves the entries past the last row
        // undrawn. Where a scene shows the row past the box, the items
        // would be drawn there, which is refused.
        let rows: Vec<i64> = match rows.iter().position(|&r| in_box(r) != whole) {
            Some(cut) if whole && !self.fixed_row_shown_somewhere(rows[cut]) => {
                rows[..cut].to_vec()
            }
            _ => rows,
        };
        if rows.iter().any(|&r| in_box(r) != whole) {
            return Err(self.unsupported("a `menu targets` down rows partly in its message box", o));
        }
        let mut places = Vec::with_capacity(rows.len());
        for &row in &rows {
            let one = |col: i64| Run {
                layer,
                col,
                row,
                glyphs: vec![' '],
            };
            let cell = self.run_address(o, &one(x))?;
            let write = if whole {
                let w = self.run_address(
                    o,
                    &Run {
                        layer,
                        col: 0,
                        row,
                        glyphs: vec![' '; BOX_COLS],
                    },
                )?;
                if w.wrapping_add(u16::from(col)) != cell {
                    return Err(self.unsupported("a `menu targets` across a map row's end", o));
                }
                w
            } else {
                cell
            };
            places.push((write, cell));
        }
        let part = 2000;
        let blank = self.literals.index(*o, part, vec![' ']);
        let cursor = glyph.then(|| {
            let mark = self.literals.index(*o, part + 1, vec![CURSOR]);
            let space = self.literals.index(*o, part + 2, vec![' ']);
            (mark, space)
        });
        Ok(MenuWait {
            cells: Vec::new(),
            enabled: Vec::new(),
            start: None,
            wrap,
            across,
            cursor,
            writes: Vec::new(),
            targets: Some(Targets {
                base,
                stride,
                count,
                hp,
                name,
                blank,
                whole,
                col: if whole { col } else { 0 },
                places,
                block: 0,
            }),
        })
    }

    /// Where `arr`'s entries lie: the first's address, the stride, how
    /// many, and the offsets of each one's `hp` and `name`; refused by
    /// name where they do not lie at fixed addresses.
    fn target_entries(
        &mut self,
        o: &Origin,
        arr: &ast::Expr,
    ) -> Result<(u16, u16, u8, u16, u16), LowerError> {
        let p = self.m.p;
        let not_fixed =
            |s: &Self| s.unsupported("a `menu targets` over an array not at a fixed address", o);
        let Type::Array(elem, _) = &arr.ty else {
            return Err(self.unsupported("a `menu targets` over no array", o));
        };
        let Type::Record(r) = &**elem else {
            return Err(self.unsupported("a `menu targets` over no array of records", o));
        };
        let field = |n: &str| {
            p.records[r.index()]
                .fields
                .iter()
                .position(|f| f.name == n)
                .and_then(|i| {
                    crate::composite::field_range(p, elem, ast::FieldIx(i as u32), self.m.refs)
                })
        };
        let (Some(hp), Some(name)) = (field("hp"), field("name")) else {
            return Err(LowerError::Internal(
                "a targets record with no `hp` or `name`".into(),
            ));
        };
        let parts = self.parts(arr)?;
        let addr = |o: &Operand| match o {
            Operand::Abs { address, .. } => Some(*address),
            _ => None,
        };
        let addrs: Option<Vec<u16>> = parts.iter().map(addr).collect();
        let addrs = addrs.ok_or_else(|| not_fixed(self))?;
        let last = p.records[r.index()].fields.len().saturating_sub(1);
        let per = crate::composite::field_range(p, elem, ast::FieldIx(last as u32), self.m.refs)
            .map(|f| f.end)
            .ok_or_else(|| LowerError::Internal("a targets record's leaves".into()))?;
        if per == 0 || addrs.len() % per != 0 {
            return Err(LowerError::Internal("a targets array's leaves".into()));
        }
        let count = addrs.len() / per;
        let count = u8::try_from(count)
            .map_err(|_| self.unsupported("a `menu targets` over more than 255 entries", o))?;
        let base = addrs[0];
        let stride = if count > 1 {
            addrs[per].wrapping_sub(base)
        } else {
            0
        };
        // Every entry lies `stride` on from the last, its leaves as the
        // first's.
        for (i, &a) in addrs.iter().enumerate() {
            let (e, l) = (i / per, i % per);
            if a != addrs[l].wrapping_add(stride.wrapping_mul(e as u16)) {
                return Err(not_fixed(self));
            }
        }
        Ok((
            base,
            stride,
            count,
            addrs[hp.start].wrapping_sub(base),
            addrs[name.start].wrapping_sub(base),
        ))
    }
}
