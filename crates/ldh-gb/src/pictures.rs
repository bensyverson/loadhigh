//! `blit` on the ROM (patterns.md Errata 260): LIR's `Blit`, through
//! blit.asm's loop, each picture's cells as ROM data, and `PicturesInit`,
//! which copies the blitted pictures' tiles into video memory at start-up
//! with the LCD off, as SpritesInit copies the sheets' (ldh-lower
//! blits.rs places them past the sprites').

use ldh_ir::lir::{BlitPicture, Op, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::banks::Unit;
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

/// Whether some `blit`'s picture is a handle computed at run time, whose
/// lookup needs the table of picture labels.
fn any_handle(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                Op::Blit {
                    picture: BlitPicture::Computed(_),
                    ..
                }
            )
        })
}

/// Whether some picture's tiles are placed: `PICTURES`, which has
/// runtime.asm call `PicturesInit`.
fn has_tiles(p: &Program) -> bool {
    p.pictures.iter().any(|x| !x.tiles.is_empty())
}

/// `BlitHandle` where some `blit`'s picture is computed at run time; a
/// program whose blits all name their pictures keeps the bytes of its
/// ROM as they were.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if any(p) && p.queue.is_none() {
        return Err(EmitError::Lir(
            "a `blit` with no write queue's layer".into(),
        ));
    }
    if has_tiles(p) {
        a.op("DEF PICTURES EQU 1");
    }
    if any_handle(p) {
        a.op("DEF PICTURE_HANDLES EQU 1");
    }
    Ok(())
}

/// `Blit`: the row and column into B and C, the picture into HL, then
/// blit.asm's `Blit`; first, with `allow_tear`, the tick's group opted in
/// to tearing, as a text's is (text.rs ▸ text). A computed picture's
/// handle is its index in the program's pictures, which blit.asm's
/// `BlitHandle` turns into the picture's label through `PictureTable`.
pub(crate) fn blit(
    a: &mut Asm,
    p: &Program,
    picture: &BlitPicture,
    col: &Operand,
    row: &Operand,
    allow_tear: bool,
) -> Result<(), EmitError> {
    if let BlitPicture::Fixed(picture) = picture
        && *picture >= p.pictures.len()
    {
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
    match picture {
        BlitPicture::Fixed(picture) => {
            a.op(format!("ld hl, {}", label(*picture)));
            a.op("call Blit");
        }
        BlitPicture::Computed(handle) => {
            load_byte(a, handle, 0);
            a.op("call BlitHandle");
        }
    }
    Ok(())
}

fn bytes(a: &mut Asm, data: &[u8]) {
    for chunk in data.chunks(16) {
        let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
        a.op(format!("db {}", list.join(", ")));
    }
}

/// Each blitted picture's size and cells, and the routine that copies the
/// placed tiles into video memory, in ROM0; the tiles themselves, in bank
/// 1 where the layout is unbanked (ROM0 is the scarcer; bank 1 is mapped
/// from power-on, as for a tileset's tiles), else a unit the plan places
/// in a switchable bank, which the copy maps around it.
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
    if any_handle(p) {
        a.section(file, 1, "picture handles", "ROM0");
        a.label("PictureTable");
        for i in 0..p.pictures.len() {
            a.op(format!("dw {}", label(i)));
        }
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
    let mut pictures: Vec<_> = p.pictures.iter().filter(|x| !x.tiles.is_empty()).collect();
    pictures.sort_by_key(|x| x.first_tile);
    let total: usize = pictures.iter().map(|x| x.tiles.len()).sum();
    let banked = a.bank.banked();
    a.section(file, 1, "picture init", "ROM0");
    a.comment("Start-up, the LCD off: the blitted pictures' tiles into video memory.");
    a.label("PicturesInit");
    if banked {
        a.op("ldh a, [hCurBank]");
        a.op("push af");
        a.op("ld a, BANK(PictureTiles)");
        a.op("ldh [hCurBank], a");
        a.op("ld [rROMB0], a");
    }
    a.op("ld hl, PictureTiles");
    a.op(format!(
        "ld de, {}",
        hex((TILE_BLOCK + TILE_BYTES * first) as u16)
    ));
    a.op(format!("ld bc, {total}"));
    a.label(".copy");
    a.op("ld a, b");
    a.op("or c");
    a.op(if banked { "jr z, .done" } else { "ret z" });
    a.op("ld a, [hl+]");
    a.op("ld [de], a");
    a.op("inc de");
    a.op("dec bc");
    a.op("jr .copy");
    if banked {
        a.label(".done");
        a.op("pop af");
        a.op("ldh [hCurBank], a");
        a.op("ld [rROMB0], a");
        a.op("ret");
    }
    if banked {
        a.unit_section((file, 1, "picture tiles"), "ROMX", Unit::PictureTiles);
    } else {
        a.section(file, 1, "picture tiles", crate::rom0::BANK1);
    }
    a.label("PictureTiles");
    for x in pictures {
        bytes(a, &x.tiles);
    }
}
