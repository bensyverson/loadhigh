//! Sprite parts composed at build time (09 ▸ Sprite parts, Revisions 25 to
//! 27; 04 §7 ▸ Sprite parts, Revision 168): every frame drawn under every
//! look, a later part's painted pixel replacing the picture's and its
//! clear one leaving it, later parts over earlier ones; each distinct
//! composed unit kept once, matched exactly (no flips, since a flip is the
//! object's); the slots the frames' cells share; and for each slot the
//! index from the look to its unit.
//!
//! A later part's `shift` (04 §7 ▸ Sprite parts, shifts) moves its drawing by
//! whole pixels in a frame, under one variant of the first part: the part's
//! picture is moved before the frame's units are composed, and a pixel moved
//! past the frame's edge is dropped ([`clips`] counts them for the build's
//! warning). The part is then no longer drawn alike over every frame, so a
//! cell's slot is shared by the frames that show the same unit there *and*
//! the same later parts' drawing there; a frame that paints nothing at a
//! position takes no slot there.
//!
//! The pixels are the converted sheets' color indices, index 0 clear (a
//! part's clear pixel is its PNG's alpha 0, which gbcli converts to index
//! 0, question 476 (a)), and each opaque index its shade: the conversion
//! makes every sprite sheet's indices its shades (question 886 (a),
//! which replaced question 782 (a)'s remap into the sprite's own sheet's
//! order), so a part may paint any shade but white.
//!
//! [`compose`] works on cells, so it is tested without gbcli; [`parts`]
//! reads the cells from the converted sheets.

use std::collections::HashMap;

use ldh_interp::{Art, ConvertedImage};
use ldh_ir::ast::{AssetData, Program, ShiftDecl};

use crate::part_shift::Drawn;
pub use crate::part_shift::{Clip, clips};
use ldh_ir::lir::{PartSlot, PartsArt, SlotObject, UNIT_BYTES};

use crate::AssetError;

/// One 8x16 unit's color indices, 8 a row, 16 rows.
pub type Unit = [u8; 128];

/// A unit's place in a frame's cells: `None` where the sheet leaves it
/// clear.
pub(crate) type Cell = Option<Unit>;

/// A parted sprite's sheets as cells: each frame's units in reading order.
pub struct Sheets {
    pub name: String,
    /// A frame's size in pixels, whole 8x16 units.
    pub width: u16,
    pub height: u16,
    /// Each part's variant count, in declaration order.
    pub variants: Vec<u16>,
    /// The sprite's own sheet: `base[first-part variant][frame][unit]`.
    pub base: Vec<Vec<Vec<Cell>>>,
    /// Each later part's sheet: `later[part − 1][first-part variant]
    /// [its variant][unit]`, each cell the size of a frame.
    pub later: Vec<Vec<Vec<Vec<Cell>>>>,
    /// Each later part's shift rules: `shifts[part − 1]`; a part past the
    /// end, or with none, is never moved.
    pub shifts: Vec<Vec<ShiftDecl>>,
}

/// The most parts a slot's mask holds.
const MAX_PARTS: usize = 8;

/// `s` composed: its store, slots, index and frames.
pub fn compose(s: &Sheets) -> Result<PartsArt, String> {
    let fail = |why: String| format!("sprite `{}`: {why}", s.name);
    let cols = usize::from(s.width / 8);
    let positions = cols * usize::from(s.height / 16);
    if s.variants.is_empty() || s.variants.len() > MAX_PARTS {
        return Err(fail(format!(
            "{} parts; a sprite has 1 to {MAX_PARTS}",
            s.variants.len()
        )));
    }
    let first = usize::from(s.variants[0]);
    let frames = s.base.first().map_or(0, Vec::len);
    if s.base.len() != first || s.base.iter().any(|row| row.len() != frames) {
        return Err(fail(format!(
            "its sheet holds {} rows; its first part has {first} variants",
            s.base.len()
        )));
    }
    if s.later.len() + 1 != s.variants.len() {
        return Err(fail("a later part has no sheet".into()));
    }
    for (p, sheet) in s.later.iter().enumerate() {
        let own = usize::from(s.variants[p + 1]);
        if sheet.len() != first || sheet.iter().any(|row| row.len() != own) {
            return Err(fail(format!(
                "part {}'s sheet is {} rows of {} cells; it needs {first} rows of {own}",
                p + 1,
                sheet.len(),
                sheet.first().map_or(0, Vec::len)
            )));
        }
    }
    let cells = s
        .base
        .iter()
        .flatten()
        .chain(s.later.iter().flatten().flatten());
    if cells.clone().any(|c| c.len() != positions) {
        return Err(fail(format!("a cell is not {positions} units")));
    }
    for (p, rules) in s.shifts.iter().enumerate() {
        if p >= s.later.len() && !rules.is_empty() {
            return Err(fail(format!(
                "a shift on part {}, which has no sheet",
                p + 1
            )));
        }
        for r in rules {
            let own = usize::from(s.variants[p + 1]);
            if usize::from(r.when) >= first
                || r.except.iter().any(|&e| usize::from(e) >= own)
                || r.frames.iter().any(|f| usize::from(f.frame) >= frames)
            {
                return Err(fail(format!(
                    "a shift of part {} names a variant or a frame the sprite lacks",
                    p + 1
                )));
            }
        }
    }
    let drawn = Drawn::new(s, frames);
    // A later part with shifts is drawn differently in different frames, so
    // its cells at a position are part of a slot's identity.
    let shifted: Vec<bool> = (0..s.later.len())
        .map(|p| s.shifts.get(p).is_some_and(|r| !r.is_empty()))
        .collect();
    let mut store = Store::default();
    let mut slots = Vec::new();
    let mut objects = vec![Vec::new(); frames];
    for pos in 0..positions {
        let mut taken: Vec<(u8, Vec<Cell>, Vec<Cell>, u16)> = Vec::new();
        for (f, frame_objects) in objects.iter_mut().enumerate() {
            let column: Vec<Cell> = (0..first)
                .map(|v| s.base[v][f][pos].filter(|u| painted(&Some(*u))))
                .collect();
            // The later parts that paint here in this frame, under any look.
            let mut mask = 1u8;
            let mut key: Vec<Cell> = Vec::new();
            for p in 0..s.later.len() {
                if !drawn.paints(f, p, pos) {
                    continue;
                }
                mask |= 2 << p;
                if shifted[p] {
                    for (v0, row) in s.later[p].iter().enumerate() {
                        for v in 0..row.len() {
                            key.push(drawn.of(f, p, v0, v)[pos].filter(|u| painted(&Some(*u))));
                        }
                    }
                }
            }
            if mask == 1 && column.iter().all(Option::is_none) {
                continue;
            }
            let found = taken
                .iter()
                .find(|(m, c, k, _)| *m == mask && *c == column && *k == key);
            let slot = match found {
                Some(&(.., slot)) => slot,
                None => {
                    let slot = u16::try_from(slots.len())
                        .map_err(|_| fail("more than 65,535 slots".into()))?;
                    slots.push(PartSlot {
                        mask,
                        entries: entries(s, &drawn, &column, mask, pos, f, &mut store)?,
                    });
                    taken.push((mask, column, key, slot));
                    slot
                }
            };
            frame_objects.push(SlotObject {
                dx: (pos % cols * 8) as u16,
                dy: (pos / cols * 16) as u16,
                slot,
            });
        }
    }
    Ok(PartsArt {
        name: s.name.clone(),
        width: s.width,
        height: s.height,
        variants: s.variants.clone(),
        units: store.bytes,
        slots,
        frames: objects,
    })
}

/// The entries of a slot whose frames' own units at `pos` are `column`, drawn
/// as frame `f` shows the later parts:
/// one for each combination of the variants of the parts in `mask`, mixed
/// radix in declaration order, the first part the most significant digit.
fn entries(
    s: &Sheets,
    drawn: &Drawn<'_>,
    column: &[Cell],
    mask: u8,
    pos: usize,
    f: usize,
    store: &mut Store,
) -> Result<Vec<Option<u16>>, String> {
    let parts: Vec<usize> = (0..s.variants.len())
        .filter(|&p| mask & (1 << p) != 0)
        .collect();
    let count: usize = parts.iter().map(|&p| usize::from(s.variants[p])).product();
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let mut look = vec![0usize; s.variants.len()];
        let mut rest = k;
        for &p in parts.iter().rev() {
            let n = usize::from(s.variants[p]);
            look[p] = rest % n;
            rest /= n;
        }
        let mut unit = column[look[0]].unwrap_or([0; 128]);
        for p in 0..s.later.len() {
            if mask & (2 << p) == 0 {
                continue;
            }
            if let Some(over) = &drawn.of(f, p, look[0], look[p + 1])[pos] {
                for (px, &c) in unit.iter_mut().zip(over) {
                    if c != 0 {
                        *px = c;
                    }
                }
            }
        }
        out.push(if painted(&Some(unit)) {
            Some(
                store.keep(&unit).ok_or_else(|| {
                    format!("sprite `{}`: more than 65,535 distinct units", s.name)
                })?,
            )
        } else {
            None
        });
    }
    Ok(out)
}

/// Whether a cell paints any pixel.
pub(crate) fn painted(c: &Cell) -> bool {
    c.is_some_and(|u| u.iter().any(|&p| p != 0))
}

/// The distinct units, each once, in the order first kept.
#[derive(Default)]
struct Store {
    bytes: Vec<u8>,
    known: HashMap<[u8; UNIT_BYTES], u16>,
}

impl Store {
    /// The number of `unit`'s 2bpp in the store, kept now if new.
    fn keep(&mut self, unit: &Unit) -> Option<u16> {
        let data = encode(unit);
        if let Some(&n) = self.known.get(&data) {
            return Some(n);
        }
        let n = u16::try_from(self.known.len()).ok()?;
        self.known.insert(data, n);
        self.bytes.extend_from_slice(&data);
        Some(n)
    }
}

/// A unit's 2bpp, as gbcli writes it: each row's low plane, then its high.
fn encode(unit: &Unit) -> [u8; UNIT_BYTES] {
    let mut out = [0; UNIT_BYTES];
    for (y, row) in unit.chunks(8).enumerate() {
        for (x, &c) in row.iter().enumerate() {
            out[2 * y] |= (c & 1) << (7 - x);
            out[2 * y + 1] |= ((c >> 1) & 1) << (7 - x);
        }
    }
    out
}

/// Every parted sprite of `program` whose sheets `art` holds, composed, in
/// declaration order. A sprite whose own sheet the host did not convert
/// draws nothing and is left out, as the interpreter draws nothing for an
/// image it was not given.
pub fn parts(program: &Program, art: &Art) -> Result<Vec<PartsArt>, AssetError> {
    gather(program, art)?
        .iter()
        .map(|s| {
            compose(s).map_err(|why| AssetError::Parts {
                sprite: s.name.clone(),
                why,
            })
        })
        .collect()
}

/// What each parted sprite's shifts drop past its frame's edge, as
/// `(sprite, clip)`, in declaration order (04 §7 ▸ Sprite parts, shifts).
pub fn part_clips(program: &Program, art: &Art) -> Result<Vec<(String, Clip)>, AssetError> {
    Ok(gather(program, art)?
        .iter()
        .flat_map(|s| clips(s).into_iter().map(|c| (s.name.clone(), c)))
        .collect())
}

/// Each parted sprite of `program` whose sheets `art` holds, as cells, in
/// declaration order.
fn gather(program: &Program, art: &Art) -> Result<Vec<Sheets>, AssetError> {
    let mut assets: Vec<_> = program
        .assets
        .iter()
        .filter(|a| !a.parts.is_empty())
        .collect();
    assets.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    let mut out = Vec::new();
    for a in assets {
        let AssetData::Sprite { size, .. } = &a.data else {
            continue;
        };
        let Some(base) = art.images.get(&a.name) else {
            continue;
        };
        let fail = |why: String| AssetError::Parts {
            sprite: a.name.clone(),
            why,
        };
        let width = size.width.next_multiple_of(8);
        let height = size.height.next_multiple_of(16);
        let variants: Vec<u16> = a
            .parts
            .iter()
            .map(|p| program.enums[p.ty.index()].members.len() as u16)
            .collect();
        let grid = |image: &ConvertedImage| -> Vec<Vec<Vec<Cell>>> {
            let (fu, fv) = (u32::from(width / 8), u32::from(height / 16));
            let cols = image.asset.width / fu;
            let rows = image.asset.height / image.object_tiles() / fv;
            (0..rows)
                .map(|r| {
                    (0..cols)
                        .map(|c| {
                            (0..fu * fv)
                                .map(|pos| unit(image, c * fu + pos % fu, r * fv + pos / fu))
                                .collect()
                        })
                        .collect()
                })
                .collect()
        };
        let mut later = Vec::new();
        for p in a.parts.iter().skip(1) {
            let key = format!("{}.{}", a.name, p.name);
            let image = art
                .images
                .get(&key)
                .ok_or_else(|| fail(format!("part `{}` has no converted sheet", p.name)))?;
            later.push(grid(image));
        }
        out.push(Sheets {
            name: a.name.clone(),
            width,
            height,
            variants,
            base: grid(base),
            later,
            shifts: a.parts.iter().skip(1).map(|p| p.shifts.clone()).collect(),
        });
    }
    Ok(out)
}

/// The unit at (`ux`, `uy`) of a sheet, in 8 x 16 units, as its source
/// draws it: the kept unit with the converter's flips undone.
fn unit(image: &ConvertedImage, ux: u32, uy: u32) -> Cell {
    let e = image.tile_at(ux, uy)?;
    let (fx, fy) = (
        matches!(e.flip, gbcli_protocol::Flip::X | gbcli_protocol::Flip::Xy),
        matches!(e.flip, gbcli_protocol::Flip::Y | gbcli_protocol::Flip::Xy),
    );
    let mut out = [0; 128];
    for y in 0..16u8 {
        for x in 0..8u8 {
            let sx = if fx { 7 - x } else { x };
            let sy = if fy { 15 - y } else { y };
            out[usize::from(y) * 8 + usize::from(x)] =
                image.pixel(e.index + u32::from(sy / 8), sx, sy % 8);
        }
    }
    Some(out)
}
