//! `settile` on the cartridge (patterns.md Errata 23, 36, 72, 440): which of
//! maps.asm's routines each write calls (a named map's, or for a handle the
//! table that looks the map's storage up), and the equates that gate them.

use ldh_ir::lir::{Op, Operand, Program};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::load_byte;
use crate::maps::{any_edits, cell16, logs};

/// Whether map `h` is a `ram` map the camera streams as a ring: its
/// shadow's cells past the hardware map are drawn while the ring holds
/// them (maps.asm ▸ MapSetTileRing).
pub(crate) fn ring_ram(p: &Program, h: usize) -> bool {
    p.maps.get(h).is_some_and(|m| m.shadow.is_some())
        && crate::stream::stream(p).is_some_and(|s| s.maps.get(h).copied().flatten().is_some())
}

/// Whether some `ram` map is streamed as a ring.
pub(crate) fn any_ring_ram(p: &Program) -> bool {
    (0..p.maps.len()).any(|h| ring_ram(p, h))
}

/// Whether some map has a `ram` shadow, which `settile` through a handle
/// not named writes by looking the map's storage up ([`settile_table`]).
fn any_shadow(p: &Program) -> bool {
    p.maps.iter().any(|m| m.shadow.is_some())
}

/// Every `settile` of the program's code.
pub(crate) fn settiles(p: &Program) -> impl Iterator<Item = &Operand> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::SetTile { map, .. } => Some(map),
            _ => None,
        })
}

/// Whether a `settile` of the program names its map by a handle value,
/// not a constant.
fn has_handle_settile(p: &Program) -> bool {
    any_shadow(p) && settiles(p).any(|m| !matches!(m, Operand::Imm { .. }))
}

/// Whether a `settile` writes a `cell 16` map (maps.asm ▸ MapSetTile16,
/// queue.asm ▸ QAppendPair): a constant handle naming a map shown as one,
/// or a handle value in a program with a `cell 16` shadow.
pub(crate) fn has_settile16(p: &Program) -> bool {
    settiles(p).any(|m| matches!(m, Operand::Imm { value, .. } if cell16(p, *value)))
        || (has_handle_settile(p) && p.maps.iter().any(|m| m.shadow.is_some() && m.tiles == 2))
}

/// `MapSetTileAny`: a `settile` of a handle not named, in a program with a
/// `ram` shadow, jumps through a table of each map's routine by its
/// handle: an `edits` map's log (MapSetTileEdits), a shadowed map's
/// shadow (MapSetTile, MapSetTile16 for a `cell 16` one), and for a map
/// with neither, which the interpreter stops, a stop. A `ram` map no
/// scene shows has no shadow and is that stop too; the lowering refuses a
/// handle that can name one (ldh-lower run_scenes.rs ▸ no_shadow_reach).
pub(crate) fn settile_table(a: &mut Asm, p: &Program, file: &str) {
    if !has_handle_settile(p) {
        return;
    }
    a.section(file, 1, "map settile by handle", "ROM0");
    a.label("MapSetTileAny:");
    a.op("ld c, a");
    a.op("add a");
    a.op("add LOW(MapSetTileTable)");
    a.op("ld l, a");
    a.op("adc HIGH(MapSetTileTable)");
    a.op("sub l");
    a.op("ld h, a");
    a.op("ld a, [hl+]");
    a.op("ld h, [hl]");
    a.op("ld l, a");
    a.op("ld a, c");
    a.op("jp hl");
    a.label("MapNoStorage");
    a.op("ld b, b");
    a.op("jr MapNoStorage");
    a.label("MapSetTileTable");
    for (h, m) in p.maps.iter().enumerate() {
        let target = if m.edits.is_some() {
            "MapSetTileEdits"
        } else if ring_ram(p, h) {
            "MapSetTileRing"
        } else if m.shadow.is_none() {
            "MapNoStorage"
        } else if m.tiles == 2 {
            "MapSetTile16"
        } else {
            "MapSetTile"
        };
        a.op(format!("dw {target}"));
    }
}

/// `settile`: the column, row and kind into hMapX, hMapY and hMapT, the
/// handle into A, then `MapSetTile`, or `MapSetTile16` for a `cell 16`
/// map; first, with `allow_tear`, the tick's group opted in to tearing, as
/// a text's is (text.rs ▸ text). The lowering names the map (ldh-lower
/// maps.rs ▸ settile), so its handle is a constant.
pub(crate) fn settile(
    a: &mut Asm,
    p: &Program,
    map: &Operand,
    cx: &Operand,
    cy: &Operand,
    tile: &Operand,
    allow_tear: bool,
) -> Result<(), EmitError> {
    if allow_tear {
        a.op("call TearOptIn");
    }
    for (o, word) in [(cx, "hMapX"), (cy, "hMapY")] {
        if o.ty().bytes() != 2 {
            return Err(EmitError::Lir(
                "a map cell's column or row not an i16".into(),
            ));
        }
        for i in 0..2 {
            load_byte(a, o, i);
            a.op(format!("ldh [{word} + {i}], a"));
        }
    }
    load_byte(a, tile, 0);
    a.op("ldh [hMapT], a");
    let handle = !matches!(map, Operand::Imm { .. });
    if handle && any_shadow(p) {
        load_byte(a, map, 0);
        a.op("call MapSetTileAny");
        return Ok(());
    }
    if logs(p, map) || (handle && any_edits(p)) {
        // A handle not named, in a program with no shadow: its map's log,
        // or a stop where it has none (maps.asm ▸ MapSetTileEdits).
        load_byte(a, map, 0);
        a.op("call MapSetTileEdits");
        return Ok(());
    }
    if let Operand::Imm { value, .. } = *map
        && usize::try_from(value).is_ok_and(|h| ring_ram(p, h))
    {
        load_byte(a, map, 0);
        a.op("call MapSetTileRing");
        return Ok(());
    }
    let wide = match *map {
        Operand::Imm { value, .. } => cell16(p, value),
        _ => {
            return Err(EmitError::Lir(
                "a `settile` of a map not constant in a program with no map storage".into(),
            ));
        }
    };
    load_byte(a, map, 0);
    a.op(if wide {
        "call MapSetTile16"
    } else {
        "call MapSetTile"
    });
    Ok(())
}
