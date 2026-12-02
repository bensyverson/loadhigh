//! A later part's `shift` applied to its picture (04 §7 ▸ Sprite parts ▸
//! Shifts): the part's cells moved per frame and look before the frame's
//! units are composed (parts.rs), and the painted pixels the move drops past
//! the frame's edge, which `ldh build` warns of.

use std::collections::HashMap;

use ldh_ir::ast::ShiftDecl;

use crate::parts::{Cell, Sheets, painted};

/// A pixel offset, right and down.
type Offset = (i32, i32);

/// The offset of later part `p` (counted from the first later part) in
/// frame `f` while first-part variant `v0` is worn and its own variant is
/// `v`: the rule keyed by `v0` that lists `f` and does not except `v`.
fn offset(rules: &[ShiftDecl], f: usize, v0: usize, v: usize) -> Offset {
    rules
        .iter()
        .filter(|r| usize::from(r.when) == v0 && !r.except.iter().any(|&e| usize::from(e) == v))
        .find_map(|r| r.frames.iter().find(|fs| usize::from(fs.frame) == f))
        .map_or((0, 0), |fs| (i32::from(fs.dx), i32::from(fs.dy)))
}

/// `cells`, a frame's units in reading order `cols` across, moved by
/// `(dx, dy)`, and how many painted pixels fell outside the frame.
fn moved(cells: &[Cell], cols: usize, (dx, dy): Offset) -> (Vec<Cell>, u32) {
    let (w, h) = (cols as i32 * 8, (cells.len() / cols) as i32 * 16);
    let mut out = vec![[0u8; 128]; cells.len()];
    let mut lost = 0;
    for (pos, cell) in cells.iter().enumerate() {
        let Some(unit) = cell else { continue };
        let (ox, oy) = ((pos % cols) as i32 * 8 + dx, (pos / cols) as i32 * 16 + dy);
        for (i, &c) in unit.iter().enumerate().filter(|(_, c)| **c != 0) {
            let (x, y) = (ox + (i % 8) as i32, oy + (i / 8) as i32);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                let at = (y / 16) as usize * cols + (x / 8) as usize;
                out[at][(y % 16) as usize * 8 + (x % 8) as usize] = c;
            } else {
                lost += 1;
            }
        }
    }
    let cells = out
        .into_iter()
        .map(|u| painted(&Some(u)).then_some(u))
        .collect();
    (cells, lost)
}

/// `(frame, later part, first-part variant, variant)`.
type MovedKey = (usize, usize, usize, usize);

/// Every later part's picture as each frame shows it: the sheet's own cells
/// where a frame is not moved, the moved cells where it is.
pub(crate) struct Drawn<'s> {
    s: &'s Sheets,
    /// `(frame, later part, first-part variant, variant)` to its cells and
    /// the pixels its move dropped, where the offset is not zero.
    pub(crate) moved: HashMap<MovedKey, (Vec<Cell>, u32)>,
}

impl<'s> Drawn<'s> {
    pub(crate) fn new(s: &'s Sheets, frames: usize) -> Self {
        let cols = usize::from(s.width / 8);
        let mut moved_cells = HashMap::new();
        for (p, sheet) in s.later.iter().enumerate() {
            let rules = s.shifts.get(p).map_or(&[][..], Vec::as_slice);
            if rules.is_empty() {
                continue;
            }
            for f in 0..frames {
                for (v0, row) in sheet.iter().enumerate() {
                    for (v, cells) in row.iter().enumerate() {
                        let by = offset(rules, f, v0, v);
                        if by != (0, 0) {
                            moved_cells.insert((f, p, v0, v), moved(cells, cols, by));
                        }
                    }
                }
            }
        }
        Drawn {
            s,
            moved: moved_cells,
        }
    }

    /// Later part `p`'s cells in frame `f`, under first-part variant `v0`
    /// and its variant `v`.
    pub(crate) fn of(&self, f: usize, p: usize, v0: usize, v: usize) -> &[Cell] {
        match self.moved.get(&(f, p, v0, v)) {
            Some((cells, _)) => cells,
            None => &self.s.later[p][v0][v],
        }
    }

    /// Whether later part `p` paints at `pos` in frame `f` under any look.
    pub(crate) fn paints(&self, f: usize, p: usize, pos: usize) -> bool {
        self.s.later[p]
            .iter()
            .enumerate()
            .any(|(v0, row)| (0..row.len()).any(|v| painted(&self.of(f, p, v0, v)[pos])))
    }
}

/// Painted pixels a shift moved past the frame's edge: part `part` (its
/// index among all the sprite's parts), variant `variant`, in `frame`, while
/// the first part wears `first`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub part: usize,
    pub variant: usize,
    pub first: usize,
    pub frame: usize,
    pub pixels: u32,
}

/// What `s`'s shifts drop past the frame's edge, in part, first-part
/// variant, variant, frame order.
pub fn clips(s: &Sheets) -> Vec<Clip> {
    let frames = s.base.first().map_or(0, Vec::len);
    let drawn = Drawn::new(s, frames);
    let mut out: Vec<Clip> = drawn
        .moved
        .iter()
        .filter(|(_, (_, lost))| *lost > 0)
        .map(|(&(frame, p, first, variant), (_, lost))| Clip {
            part: p + 1,
            variant,
            first,
            frame,
            pixels: *lost,
        })
        .collect();
    out.sort_by_key(|c| (c.part, c.first, c.variant, c.frame));
    out
}
