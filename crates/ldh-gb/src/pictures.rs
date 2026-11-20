//! `blit` on the ROM (patterns.md Errata 260): LIR's `Blit`, through
//! blit.asm's loop, each picture's cells as ROM data, and `PicturesInit`,
//! which copies the blitted pictures' tiles into video memory at start-up
//! with the LCD off, as SpritesInit copies the sheets' (ldh-lower
//! blits.rs places them past the sprites').

use ldh_ir::lir::{Op, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::load_byte;

/// blit.asm, embedded after the write queue's layer.
pub(crate) const BLIT: &str = include_str!("blit.asm");

/// The `$8000` block's first tile, which objects and the background share
/// (LCDC bit 4 set), and a tile's bytes.
const TILE_BLOCK: u32 = 0x8000;
const TILE_BYTES: u32 = 16;

fn label(i: usize) -> String {
    format!("BlitPicture{i}")
}

/// Whether the program blits.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::Blit { .. }))
}

/// Whether some picture's tiles are placed: `PICTURES`, which has
/// runtime.asm call `PicturesInit`.
fn has_tiles(p: &Program) -> bool {
    p.pictures.iter().any(|x| !x.tiles.is_empty())
}

/// `PICTURES` where a picture's tiles are placed.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if any(p) && p.queue.is_none() {
        return Err(EmitError::Lir(
            "a `blit` with no write queue's layer".into(),
        ));
    }
    if has_tiles(p) {
        a.op("DEF PICTURES EQU 1");
    }
    Ok(())
}

/// `Blit`: the row and column into B and C, the picture into HL, then
/// blit.asm's `Blit`; first, with `allow_tear`, the tick's group opted in
/// to tearing, as a text's is (text.rs ▸ text).
pub(crate) fn blit(
    a: &mut Asm,
    p: &Program,
    picture: usize,
    col: &Operand,
    row: &Operand,
    allow_tear: bool,
) -> Result<(), EmitError> {
    if picture >= p.pictures.len() {
        return Err(EmitError::Lir(format!("a `blit` of no picture {picture}")));
    }
    if allow_tear {
        a.op("call TearOptIn");
    }
    load_byte(a, row, 0);
    // The row waits in B, not on the stack, which a column read through the
    // saved base (code.rs ▸ saved_hl) pops; load_byte keeps B and C.
    a.op("ld b, a");
    load_byte(a, col, 0);
    a.op("ld c, a");
    a.op(format!("ld hl, {}", label(picture)));
    a.op("call Blit");
    Ok(())
}

fn bytes(a: &mut Asm, data: &[u8]) {
    for chunk in data.chunks(16) {
        let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
        a.op(format!("db {}", list.join(", ")));
    }
}

/// Each blitted picture's size and cells, and the placed tiles with the
/// routine that copies them into video memory, in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    for (i, x) in p.pictures.iter().enumerate() {
        a.section(file, 1, &format!("picture {}", x.name), "ROM0");
        a.label(label(i));
        a.op(format!("db {}, {}", x.width, x.height));
        bytes(a, &x.cells);
    }
    if !has_tiles(p) {
        return;
    }
    // The placed pictures' tiles are one run from the first one's.
    let first = p
        .pictures
        .iter()
        .filter(|x| !x.tiles.is_empty())
        .map(|x| u32::from(x.first_tile))
        .min()
        .unwrap_or(0);
    a.section(file, 1, "picture tiles", "ROM0");
    a.comment("Start-up, the LCD off: the blitted pictures' tiles into video memory.");
    a.label("PicturesInit");
    a.op("ld hl, PictureTiles");
    a.op(format!(
        "ld de, {}",
        hex((TILE_BLOCK + TILE_BYTES * first) as u16)
    ));
    a.op("ld bc, PictureTilesEnd - PictureTiles");
    a.label(".copy");
    a.op("ld a, b");
    a.op("or c");
    a.op("ret z");
    a.op("ld a, [hl+]");
    a.op("ld [de], a");
    a.op("inc de");
    a.op("dec bc");
    a.op("jr .copy");
    a.label("PictureTiles");
    let mut pictures: Vec<_> = p.pictures.iter().filter(|x| !x.tiles.is_empty()).collect();
    pictures.sort_by_key(|x| x.first_tile);
    for x in pictures {
        bytes(a, &x.tiles);
    }
    a.label("PictureTilesEnd");
}
