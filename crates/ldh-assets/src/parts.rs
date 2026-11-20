//! Sprite parts composed at build time (09 ▸ Sprite parts, Revisions 25 to
//! 27; 04 §7 ▸ Sprite parts, Revision 168): every frame drawn under every
//! look, a later part's painted pixel replacing the picture's and its
//! clear one leaving it, later parts over earlier ones; each distinct
//! composed unit kept once, matched exactly (no flips, since a flip is the
//! object's); the slots the frames' cells share; and for each slot the
//! index from the look to its unit.
//!
//! The pixels are the converted sheets' color indices, index 0 clear (a
//! part's clear pixel is its PNG's alpha 0, which gbcli converts to index
//! 0, question 476 (a)), in the sprite's own sheet's index order: gbcli
//! numbers each sheet's opaque shades by the shades that sheet uses,
//! lightest first, and answers that order as its OBP, so a part sheet's
//! pixel goes to its shade through its own sheet's OBP and back to an
//! index through the sprite's, and a shade the sprite's sheet has no
//! index for is refused (rulings ▸ Hundred-ninth round 5, question 782
//! (a)).
//!
//! [`compose`] works on cells, so it is tested without gbcli; [`parts`]
//! reads the cells from the converted sheets.

use std::collections::HashMap;

use ldh_interp::{Art, ConvertedImage};
use ldh_ir::ast::{AssetData, Program};
use ldh_ir::lir::{PartSlot, PartsArt, SlotObject, UNIT_BYTES};

use crate::AssetError;

/// One 8x16 unit's color indices, 8 a row, 16 rows.
pub type Unit = [u8; 128];

/// A unit's place in a frame's cells: `None` where the sheet leaves it
/// clear.
type Cell = Option<Unit>;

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
    let mut store = Store::default();
    let mut slots = Vec::new();
    let mut objects = vec![Vec::new(); frames];
    for pos in 0..positions {
        // A later part draws here when any of its variants paints here.
        let draws: Vec<bool> = s
            .later
            .iter()
            .map(|sheet| sheet.iter().flatten().any(|c| painted(&c[pos])))
            .collect();
        let mask = draws
            .iter()
            .enumerate()
            .fold(1u8, |m, (p, &d)| if d { m | 2 << p } else { m });
        let mut taken: Vec<(Vec<Cell>, u16)> = Vec::new();
        for (f, frame_objects) in objects.iter_mut().enumerate() {
            let column: Vec<Cell> = (0..first)
                .map(|v| s.base[v][f][pos].filter(|u| painted(&Some(*u))))
                .collect();
            if mask == 1 && column.iter().all(Option::is_none) {
                continue;
            }
            let slot = match taken.iter().find(|(c, _)| *c == column) {
                Some(&(_, slot)) => slot,
                None => {
                    let slot = u16::try_from(slots.len())
                        .map_err(|_| fail("more than 65,535 slots".into()))?;
                    slots.push(PartSlot {
                        mask,
                        entries: entries(s, &column, mask, pos, &mut store)?,
                    });
                    taken.push((column, slot));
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

/// The entries of a slot whose frames' own units at `pos` are `column`:
/// one for each combination of the variants of the parts in `mask`, mixed
/// radix in declaration order, the first part the most significant digit.
fn entries(
    s: &Sheets,
    column: &[Cell],
    mask: u8,
    pos: usize,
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
        for (p, sheet) in s.later.iter().enumerate() {
            if mask & (2 << p) == 0 {
                continue;
            }
            if let Some(over) = &sheet[look[0]][look[p + 1]][pos] {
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
fn painted(c: &Cell) -> bool {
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
        let own = indices(base).map_err(fail)?;
        let mut later = Vec::new();
        for p in a.parts.iter().skip(1) {
            let key = format!("{}.{}", a.name, p.name);
            let image = art
                .images
                .get(&key)
                .ok_or_else(|| fail(format!("part `{}` has no converted sheet", p.name)))?;
            let mut cells = grid(image);
            let to = remap(image, &own).map_err(fail)?;
            for unit in cells.iter_mut().flatten().flatten().flatten() {
                for px in unit.iter_mut().filter(|px| **px != 0) {
                    *px = to[usize::from(*px)].map_err(|shade| {
                        fail(format!(
                            "part `{}` paints {}, a shade the sprite's own sheet does not \
                             use, so it has no color index for it",
                            p.name,
                            SHADE_NAMES[usize::from(shade)]
                        ))
                    })?;
                }
            }
            later.push(cells);
        }
        let sheets = Sheets {
            name: a.name.clone(),
            width,
            height,
            variants,
            base: grid(base),
            later,
        };
        out.push(compose(&sheets).map_err(fail)?);
    }
    Ok(out)
}

/// The DMG shades by number, as an error names them.
const SHADE_NAMES: [&str; 4] = ["white", "light gray", "dark gray", "black"];

/// The shade each color index of `image` shows, by its OBP (gbcli's
/// `ImageAsset::obp`).
fn shades(image: &ConvertedImage) -> Result<[u8; 4], String> {
    let obp = image.asset.obp.ok_or_else(|| {
        format!(
            "gbcli answered no OBP for the sheet `{}`",
            image.asset.label
        )
    })?;
    Ok([0, 1, 2, 3].map(|i| (obp >> (2 * i)) & 3))
}

/// The color index `image` gives each opaque shade, where it has one. Its
/// indices from 1 are the shades it uses, lightest first, so index `i`
/// past 1 is in use only where its shade is darker than index `i − 1`'s
/// (an unused index's OBP bits are 0), and index 1 where the sheet keeps
/// any tile.
fn indices(image: &ConvertedImage) -> Result<[Option<u8>; 4], String> {
    let shade = shades(image)?;
    let mut out = [None; 4];
    if image.asset.tiles == 0 {
        return Ok(out);
    }
    out[usize::from(shade[1])] = Some(1);
    for i in 2..4u8 {
        let (s, before) = (shade[usize::from(i)], shade[usize::from(i - 1)]);
        if s <= before {
            break;
        }
        out[usize::from(s)] = Some(i);
    }
    Ok(out)
}

/// For each color index of the part sheet `image`, the sprite's own
/// sheet's index of the same shade (`own`, from [`indices`]), or the
/// shade it has none for.
fn remap(image: &ConvertedImage, own: &[Option<u8>; 4]) -> Result<[Result<u8, u8>; 4], String> {
    let shade = shades(image)?;
    Ok([0, 1, 2, 3].map(|i| match i {
        0 => Ok(0),
        _ => own[usize::from(shade[i])].ok_or(shade[i]),
    }))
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
