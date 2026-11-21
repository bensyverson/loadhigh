//! Typing in a variable font (04 §7 ▸ Fonts in text ▸ Speed; 05 ▸ Variable
//! fonts; 09 ▸ Fonts ▸ Where glyphs live): letters drawn as pixels into
//! tiles the text owns, by gbcli's layout rules (`gbcli help fonts`, rule
//! 4: a glyph replaces exactly its own columns at the pen, which then moves
//! right by the glyph's width), each touched tile queued as one 16-byte
//! entry of tile data, charged 16 + E.
//!
//! A line's map cells point at its owned tiles only once a letter reaches
//! them: each tick's newly reached cells of a line are one map write, queued
//! after the tick's tile data (05 ▸ Variable fonts, Revision 1156), so a
//! group torn between them shows a cell as blank or as this tick's pixels,
//! never an owned tile still holding an earlier page's; a new page needs
//! only its rows blanked (Revision 1090). Each tick the letters go in order while their
//! charges fit the tick's share; a tile two letters of one tick touch is
//! queued once, with both, and at most [`VAR_STEP_LETTERS`] letters go in
//! a step, since a letter that reaches no new tile costs no share but
//! still costs the CPU (Revision 1300). A letter a glyph the font lacks
//! takes no room and draws nothing (gbcli's `set`), but is a letter of the
//! schedule.
//!
//! The ROM's typer (ldh-gb textvar.asm) runs the same steps, so the two
//! queue the same entries in the same ticks.

use std::collections::HashMap;

use ldh_ir::ast::{AssetId, Layer};
use ldh_ir::lir::{FontArt, VAR_STEP_LETTERS};
use ldh_target::Write;

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::screen::Cell;
use crate::share::Share;

/// A variable font's glyphs the host did not convert (the placement has
/// none): `ldh` converts them, a bare interpreter is not given them.
const NO_GLYPHS: &str = "a text in a variable font whose glyphs no host converted";

/// Where an owned tile's write is addressed in the interpreter's queue: a
/// stand-in in tile data, 16-aligned, which only shapes the entry (one
/// entry of 16 bytes, never split at a page).
const OWNED_STANDIN: u16 = 0x8000;
/// The tiles the stand-in addresses cycle through, $8000 to $97FF.
const STANDIN_TILES: u16 = 384;

/// Owned tile `n`'s write of its 16 bytes of tile data.
pub(crate) fn owned_write(n: u16) -> Write {
    Write {
        address: OWNED_STANDIN + (n % STANDIN_TILES) * 16,
        length: 16,
    }
}

/// A variable font's glyphs by character: each one's width and rows.
#[derive(Clone, Debug, Default)]
pub(crate) struct VarFont {
    glyphs: HashMap<char, (u8, [u8; 8])>,
}

impl VarFont {
    fn of(art: &FontArt) -> Self {
        let glyphs = art
            .glyphs
            .iter()
            .filter_map(|g| {
                let mut chars = g.key.chars();
                let c = chars.next()?;
                chars.next().is_none().then_some((c, (g.width, g.rows)))
            })
            .collect();
        VarFont { glyphs }
    }

    /// How far the pen moves after `c`: 0 for a glyph the font lacks.
    pub(crate) fn width(&self, c: char) -> u32 {
        self.glyph(c).0.into()
    }

    /// Whether the font draws `c`; the space, as in a fixed font, is never
    /// missing.
    fn lacks(&self, c: char) -> bool {
        c != ' ' && !self.glyphs.contains_key(&c)
    }

    fn glyph(&self, c: char) -> (u8, [u8; 8]) {
        self.glyphs.get(&c).copied().unwrap_or((0, [0; 8]))
    }
}

/// Draws a glyph of `width` and `rows` into `tiles` with its column 0 at
/// pixel `x` (gbcli's layout rule 4).
pub(crate) fn draw(tiles: &mut [[u8; 8]], x: u32, width: u8, rows: [u8; 8]) {
    if width == 0 {
        return;
    }
    let t = (x / 8) as usize;
    let o = x % 8;
    let mask = (0xFF00u16 >> width) as u8;
    for (r, &row) in rows.iter().enumerate() {
        let bits = row & mask;
        tiles[t][r] = (tiles[t][r] & !(mask >> o)) | (bits >> o);
        if o + u32::from(width) > 8 {
            let back = 8 - o;
            tiles[t + 1][r] = (tiles[t + 1][r] & !(mask << back)) | (bits << back);
        }
    }
}

/// One line to type: its glyphs, the map cell of its first owned tile
/// (`col`, `row`), that tile's owned number, and where its pen starts, in
/// pixels from that tile's left edge.
#[derive(Clone, Debug)]
pub(crate) struct VarLine {
    pub glyphs: Vec<char>,
    pub row: i64,
    pub col: i64,
    pub owned: u16,
    pub pen: u32,
}

/// What one tick queues of a line: the map cells newly reached, `from`
/// to `to` (exclusive), and the tiles touched, `lo` to `hi`.
#[derive(Clone, Copy, Debug)]
struct Seg {
    map_from: u32,
    map_to: u32,
    tiles: Option<(u32, u32)>,
}

/// Lines typed letter by letter on `layer`.
pub(crate) struct Typer {
    font: VarFont,
    layer: Layer,
    lines: Vec<VarLine>,
    line: usize,
    idx: usize,
    pen: u32,
    /// The current line's owned tiles as drawn so far.
    tiles: Vec<[u8; 8]>,
    /// The current line's tiles whose map cells point at them: those
    /// before this one.
    mapped: u32,
    /// Ticks a letter, or None for `max`.
    pub every: Option<u32>,
    /// The steps to wait before the next letter, counted in the ticks the
    /// trail runs (05 ▸ Text and font).
    countdown: u32,
}

impl Typer {
    pub(crate) fn new(font: VarFont, layer: Layer, every: Option<u32>) -> Self {
        Typer {
            font,
            layer,
            lines: Vec::new(),
            line: 0,
            idx: 0,
            pen: 0,
            tiles: Vec::new(),
            mapped: 0,
            every,
            countdown: 0,
        }
    }

    /// `lines` to type from now, the first letter due.
    pub(crate) fn start(&mut self, lines: Vec<VarLine>) {
        self.lines = lines;
        self.line = 0;
        self.countdown = 0;
        self.begin_line();
    }

    fn begin_line(&mut self) {
        self.idx = 0;
        let pen = self.lines.get(self.line).map_or(0, |l| l.pen);
        self.pen = pen;
        self.mapped = pen / 8;
        self.tiles.clear();
    }

    /// Whether every line is typed.
    pub(crate) fn done(&self) -> bool {
        self.lines[self.line.min(self.lines.len())..]
            .iter()
            .enumerate()
            .all(|(i, l)| (if i == 0 { self.idx } else { 0 }) >= l.glyphs.len())
    }

    /// This step's letters: once the countdown has run out, the next one
    /// (which waits for a tick with room), or at `max` as many as the
    /// share holds, and at most [`VAR_STEP_LETTERS`] of them (04 §7 ▸
    /// Speed, Revision 1300) unless nothing bounds the tick. The cap counts
    /// every letter, one that costs no share or draws nothing too, and is
    /// tested after a line's end, so a step it ends at one has moved to the
    /// next line, as the ROM's has (textvar.asm ▸ VtType).
    pub(crate) fn step(&mut self, x: &mut Exec<'_, '_>, share: &mut Share, at: &str) -> R<()> {
        if self.every.is_some() && self.countdown > 0 {
            self.countdown -= 1;
            return Ok(());
        }
        let e = x.model.profile().write_budget.entry;
        let mut seg: Option<Seg> = None;
        let mut typed = 0u32;
        while self.line < self.lines.len() {
            if self.idx >= self.lines[self.line].glyphs.len() {
                self.flush(x, seg.take(), at)?;
                self.line += 1;
                self.begin_line();
                continue;
            }
            if typed == u32::from(VAR_STEP_LETTERS) && !share.free() {
                break;
            }
            let c = self.lines[self.line].glyphs[self.idx];
            let (w, rows) = self.font.glyph(c);
            let cost = self.cost(seg, w, e);
            if cost > share.left() {
                break;
            }
            share.spend(cost);
            if self.font.lacks(c) {
                x.world.screen.note_lacking(c);
            }
            if w > 0 {
                let (t0, t1) = touched(self.pen, w);
                if self.tiles.len() <= t1 as usize {
                    self.tiles.resize(t1 as usize + 1, [0; 8]);
                }
                draw(&mut self.tiles, self.pen, w, rows);
                let s = seg.get_or_insert(Seg {
                    map_from: self.mapped,
                    map_to: self.mapped,
                    tiles: None,
                });
                s.tiles = Some(s.tiles.map_or((t0, t1), |(lo, _)| (lo, t1)));
                if t1 >= self.mapped {
                    self.mapped = t1 + 1;
                    s.map_to = self.mapped;
                }
                self.pen += u32::from(w);
            }
            self.idx += 1;
            typed += 1;
            if let Some(k) = self.every {
                self.countdown = k - 1;
                break;
            }
        }
        self.flush(x, seg, at)
    }

    /// What the next letter, `w` px wide, adds to the tick's charge beside
    /// `seg`: each tile it touches that the tick has not, 16 + E, and its
    /// newly reached map cells, a byte each, E more when they start the
    /// tick's map write.
    fn cost(&self, seg: Option<Seg>, w: u8, e: u32) -> u32 {
        if w == 0 {
            return 0;
        }
        let (t0, t1) = touched(self.pen, w);
        let first_new = match seg.and_then(|s| s.tiles) {
            Some((_, hi)) => (hi + 1).max(t0),
            None => t0,
        };
        let tiles = (t1 + 1).saturating_sub(first_new) * (16 + e);
        let map = if t1 >= self.mapped {
            let cells = t1 + 1 - self.mapped;
            let open = seg.is_some_and(|s| s.map_to > s.map_from);
            if open { cells } else { cells + e }
        } else {
            0
        };
        tiles + map
    }

    /// One tick's queueing of a line: each tile it touched, as the letters
    /// left it, then its newly reached map cells.
    fn flush(&mut self, x: &mut Exec<'_, '_>, seg: Option<Seg>, at: &str) -> R<()> {
        let Some(seg) = seg else {
            return Ok(());
        };
        let line = &self.lines[self.line];
        if let Some((lo, hi)) = seg.tiles {
            for t in lo..=hi {
                x.queue_owned(line.owned + t as u16, self.tiles[t as usize]);
            }
        }
        if seg.map_to > seg.map_from {
            let cells: Vec<Cell> = (seg.map_from..seg.map_to)
                .map(|t| Cell::Owned(line.owned + t as u16))
                .collect();
            let col = line.col + i64::from(seg.map_from);
            let address = x
                .cell_address(self.layer, col, line.row)
                .ok_or_else(|| Unsupported::new(OUTSIDE, at))?;
            let length = cells.len() as u16;
            x.queue_write(Write { address, length }, Some(&cells))?;
        }
        Ok(())
    }
}

/// An owned tile past the hardware map's cells; the checker and the box's
/// rows keep a box's inside it.
const OUTSIDE: &str = "a variable font's owned tiles past the hardware map";

/// The tiles a glyph `w` px wide at pen `x` touches, first and last.
fn touched(x: u32, w: u8) -> (u32, u32) {
    (x / 8, (x + u32::from(w) - 1) / 8)
}

impl Exec<'_, '_> {
    /// Variable font `f`'s glyphs, as the host converted them.
    pub(crate) fn var_font(&self, f: AssetId, at: &str) -> R<VarFont> {
        let name = &self.model.typed.assets[f.index()].name;
        match self.world.placement.fonts.get(name) {
            Some(art) => Ok(VarFont::of(art)),
            None => Err(Unsupported::new(NO_GLYPHS, at).into()),
        }
    }
}
