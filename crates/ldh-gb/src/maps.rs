//! Maps (patterns.md Errata 20; their bytes are map_data.rs's): the
//! equates maps.asm reads; `props_at` and `tile_at` as calls of
//! maps.asm's routines; and a scene's `map` setting, its shadow loaded and
//! legend spawns made at the scene's start, and its picture drawn when the
//! display is off before the scene's first tick (runtime.asm ▸ MainLoop's
//! `.off`, after the old scene's queued writes land, as the interpreter's
//! `cut_draw` lands it, unqueued).

use ldh_ir::lir::{Op, Operand, Program, SceneMap};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

/// The map routines' assembly, embedded in a program with maps.
pub(crate) const MAPS: &str = include_str!("maps.asm");

/// The equates maps.asm and runtime.asm read: the flag byte of a column
/// off a map, and `MAPS` when a scene shows one.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let Some(first) = p.maps.first() else {
        return Ok(());
    };
    if p.maps.iter().any(|m| m.off_column != first.off_column) {
        return Err(EmitError::Lir("maps of two off-map flag bytes".into()));
    }
    a.op(format!("DEF MAP_OFF_COLUMN EQU {}", first.off_column));
    if p.scenes.iter().any(|s| s.map.is_some()) {
        if p.queue.is_none() {
            return Err(EmitError::Lir(
                "a scene's map with no display-off scene start to draw it in".into(),
            ));
        }
        a.op("DEF MAPS EQU 1");
    }
    if has_settile16(p) {
        a.op("DEF SETTILE16 EQU 1");
    }
    if any_edits(p) {
        a.op("DEF EDITS EQU 1");
    }
    if a.bank.banked() {
        // Each map read switches the map's bank in (maps.asm ▸ MapBankIn).
        a.op("DEF MAP_BANKS EQU 1");
    }
    Ok(())
}

/// Whether some map keeps an `edits N` log (maps.asm ▸ MapPatch).
pub(crate) fn any_edits(p: &Program) -> bool {
    p.maps.iter().any(|m| m.edits.is_some())
}

/// Whether map handle `map` is a constant naming a map with a log.
fn logs(p: &Program, map: &Operand) -> bool {
    match *map {
        Operand::Imm { value, .. } => usize::try_from(value)
            .ok()
            .and_then(|h| p.maps.get(h))
            .is_some_and(|m| m.edits.is_some()),
        _ => false,
    }
}

/// The handles of the maps shown as `cell 16` maps, two tiles a cell side.
fn cell16_maps(p: &Program) -> impl Iterator<Item = u8> + '_ {
    p.scenes
        .iter()
        .filter_map(|s| s.map.as_ref())
        .flat_map(|s| &s.options)
        .filter(|o| o.tiles == 2)
        .map(|o| o.map)
}

/// Whether map `h` is shown as a `cell 16` map.
fn cell16(p: &Program, h: i64) -> bool {
    cell16_maps(p).any(|m| i64::from(m) == h)
}

/// Whether a `settile` writes a `cell 16` map (maps.asm ▸ MapSetTile16,
/// queue.asm ▸ QAppendPair).
fn has_settile16(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::SetTile { map: Operand::Imm { value, .. }, .. } if cell16(p, *value)))
}

/// `props_at` (`flags`) or `tile_at` into `dst`: the column and row into
/// hMapX and hMapY, the handle into A, then the routine; or, for a
/// `props_at` on a constant map (ldh-opt's specialization), the routine's
/// steps inline with the map's size, row table and flag table as
/// constants (06 ▸ Optimization passes, pass 2). A banked program reads
/// through the routine: the caller runs in a switchable bank, so it
/// cannot switch the map's in itself (patterns.md Errata 168).
pub(crate) fn read(
    a: &mut Asm,
    p: &Program,
    flags: bool,
    dst: &Operand,
    map: &Operand,
    cx: &Operand,
    cy: &Operand,
) -> Result<(), EmitError> {
    if flags
        && !a.bank.banked()
        && let Operand::Imm { value, .. } = *map
        && let Some(m) = usize::try_from(value).ok().and_then(|h| p.maps.get(h))
        && m.height <= 128
        && cx.ty().bytes() == 2
        && cy.ty().bytes() == 2
        && m.edits.is_none()
    {
        return props_known(a, value, m.width, m.height, dst, cx, cy);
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
    load_byte(a, map, 0);
    a.op(if flags {
        "call MapPropsAt"
    } else {
        "call MapTileAt"
    });
    store_byte(a, dst, 0)
}

/// `props_at` on map `h` (`width` by `height`, at most 128 rows, so twice
/// a row fits a byte): MapPropsAt's steps with the descriptor's fields as
/// constants, the column kept in C. A column off the map gives
/// MAP_OFF_COLUMN, a row off it 0, as MapCell does. DE kept.
fn props_known(
    a: &mut Asm,
    h: i64,
    width: u8,
    height: u8,
    dst: &Operand,
    cx: &Operand,
    cy: &Operand,
) -> Result<(), EmitError> {
    let (col, row, done) = (a.fresh(), a.fresh(), a.fresh());
    for (o, size, off, keep) in [(cx, width, &col, true), (cy, height, &row, false)] {
        load_byte(a, o, 1);
        a.op("and a");
        a.op(format!("jr nz, {off}"));
        load_byte(a, o, 0);
        a.op(format!("cp {size}"));
        a.op(format!("jr nc, {off}"));
        if keep {
            a.op("ld c, a");
        }
    }
    a.op("add a");
    a.op(format!("add LOW(MapRows{h})"));
    a.op("ld l, a");
    a.op(format!("adc HIGH(MapRows{h})"));
    a.op("sub l");
    a.op("ld h, a");
    a.op("ld a, [hl+]");
    a.op("ld h, [hl]");
    a.op("add c");
    a.op("ld l, a");
    a.op("adc h");
    a.op("sub l");
    a.op("ld h, a");
    a.op("ld l, [hl]");
    a.op(format!("ld h, HIGH(MapFlags{h})"));
    a.op("ld a, [hl]");
    a.op(format!("jr {done}"));
    a.label(&col);
    a.op("ld a, MAP_OFF_COLUMN");
    a.op(format!("jr {done}"));
    a.label(&row);
    a.op("xor a");
    a.label(&done);
    store_byte(a, dst, 0)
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
    if logs(p, map) || (any_edits(p) && !matches!(map, Operand::Imm { .. })) {
        // A handle not named reaches here only in a program with no
        // `ram` map (ldh-lower maps.rs ▸ any_handle_logs).
        load_byte(a, map, 0);
        a.op("call MapSetTileEdits");
        return Ok(());
    }
    let wide = match *map {
        Operand::Imm { value, .. } => cell16(p, value),
        _ if cell16_maps(p).next().is_some() => {
            return Err(EmitError::Lir(
                "a `settile` of a map not constant beside a `cell 16` map".into(),
            ));
        }
        _ => false,
    };
    load_byte(a, map, 0);
    a.op(if wide {
        "call MapSetTile16"
    } else {
        "call MapSetTile"
    });
    Ok(())
}

/// Scene `si`'s map at its start, after its record: the option its
/// index picks (patterns.md Errata 36), its handle into `wMapShown` when
/// the map is chosen, the `ram` map's shadow loaded from ROM, then each
/// legend spawn made live at once.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    let Some(shown) = &p.scenes[si].map else {
        if any_edits(p) {
            // No map shown: a `settile` of an `edits` map queues nothing.
            a.op("ld a, $FF");
            a.op("ld [wMapShown], a");
        }
        return Ok(());
    };
    let Some(pick) = &shown.pick else {
        let [one] = shown.options.as_slice() else {
            return Err(EmitError::Lir(
                "a scene map of several options and no pick".into(),
            ));
        };
        if any_edits(p) {
            a.op(format!("ld a, {}", one.map));
            a.op("ld [wMapShown], a");
        }
        return option_start(a, p, (si, 0), one);
    };
    let done = a.fresh();
    let labels: Vec<String> = shown.options.iter().map(|_| a.fresh()).collect();
    let Some(last) = labels.last().cloned() else {
        return Err(EmitError::Lir("a chosen scene map of no options".into()));
    };
    load_byte(a, pick, 0);
    for (i, l) in labels.iter().enumerate() {
        a.op(format!("cp {i}"));
        a.op(format!("jp z, {l}"));
    }
    // An index past the array, which the interpreter's bounds check
    // stops: the ROM shows the last option.
    a.op(format!("jp {last}"));
    for (oi, (o, l)) in shown.options.iter().zip(&labels).enumerate() {
        a.label(l.clone());
        a.op(format!("ld a, {}", o.map));
        a.op("ld [wMapShown], a");
        option_start(a, p, (si, oi), o)?;
        a.op(format!("jp {done}"));
    }
    a.label(done);
    Ok(())
}

/// `clear_edits(map)`: the handle into A, then `MapClearEdits`; first,
/// in an `allow tear` scene, the group opted in, as `settile`'s is.
pub(crate) fn clear_edits(a: &mut Asm, map: &Operand, allow_tear: bool) {
    if allow_tear {
        a.op("call TearOptIn");
    }
    load_byte(a, map, 0);
    a.op("call MapClearEdits");
}

/// One option's start: its shadow, the picture's flag, its spawns.
fn option_start(
    a: &mut Asm,
    p: &Program,
    (si, oi): (usize, usize),
    sm: &SceneMap,
) -> Result<(), EmitError> {
    let h = usize::from(sm.map);
    let m = p
        .maps
        .get(h)
        .ok_or_else(|| EmitError::Lir(format!("no map {h}")))?;
    if let Some(shadow) = m.shadow {
        let c = a.fresh();
        a.op("push de");
        crate::map_data::bank_in(a, h);
        a.op(format!("ld hl, MapCells{h}"));
        a.op(format!("ld de, {}", hex(shadow)));
        a.op(format!("ld bc, {}", m.cells.len()));
        a.label(&c);
        a.op("ld a, [hl+]");
        a.op("ld [de], a");
        a.op("inc de");
        a.op("dec bc");
        a.op("ld a, b");
        a.op("or c");
        a.op(format!("jr nz, {c}"));
        crate::map_data::bank_out(a);
        a.op("pop de");
    }
    a.op("ld a, 1");
    a.op("ldh [hPicture], a");
    // A map larger than the screen's spawns are points (points.rs).
    crate::points::option_start(a, p, si, oi, sm);
    if sm.points.is_some() {
        return Ok(());
    }
    for s in &sm.spawns {
        // A slot taken as a spawn statement takes one (K3), then live at
        // once rather than at phase 5 (04 §7 ▸ A scene resets itself).
        crate::calls::spawn(a, s.group, &s.args, None, None, 0)?;
        let full = a.fresh();
        a.op("ld a, b");
        a.op("or c");
        a.op(format!("jr z, {full}"));
        a.op("ld h, b");
        a.op("ld l, c");
        a.op("res 7, [hl]");
        a.label(full);
    }
    Ok(())
}

/// `ScenePicture`: once a scene with a map has started (`hPicture`), its
/// map on the first hardware map, with the display off; a `cut` draws
/// none, and a scene with no map draws nothing (the screen keeps
/// what the last scene left, 04 §3 ▸ Lifecycle). A chosen map's picture
/// is the option `wMapShown` names.
pub(crate) fn picture(a: &mut Asm, p: &Program, file: &str) {
    if !p.scenes.iter().any(|s| s.map.is_some()) {
        return;
    }
    a.section(file, 1, "scene picture", "ROM0");
    a.label("ScenePicture:");
    a.op("ldh a, [hPicture]");
    a.op("and a");
    a.op("ret z");
    a.op("xor a");
    a.op("ldh [hPicture], a");
    a.op("ld a, [wScene]");
    for (si, s) in p.scenes.iter().enumerate() {
        if s.map.is_some() {
            a.op(format!("cp {si}"));
            a.op(format!("jp z, Picture_{si}"));
        }
    }
    a.op("ret");
    for (si, s) in p.scenes.iter().enumerate() {
        let Some(shown) = &s.map else { continue };
        a.label(format!("Picture_{si}:"));
        if shown.pick.is_some() {
            a.op("ld a, [wMapShown]");
            for (i, o) in shown.options.iter().enumerate() {
                a.op(format!("cp {}", o.map));
                a.op(format!("jp z, Picture_{si}_{i}"));
            }
            a.op("ret");
        }
        for (i, sm) in shown.options.iter().enumerate() {
            let h = usize::from(sm.map);
            let Some(m) = p.maps.get(h) else { continue };
            if shown.pick.is_some() {
                a.label(format!("Picture_{si}_{i}:"));
            }
            let t = u16::from(sm.tiles.max(1));
            crate::map_data::bank_in(a, h);
            for r in 0..u16::from(sm.rows) {
                for sub in 0..t {
                    a.op(format!("ld hl, MapCells{h} + {}", r * u16::from(m.width)));
                    a.op(format!("ld de, {}", hex(sm.at + (r * t + sub) * sm.stride)));
                    if t == 1 {
                        a.op(format!("ld bc, ({} << 8) | {}", sm.cols, m.first_tile));
                        a.op("call MapPictureRow");
                    } else {
                        // A `cell 16` row's top tiles, then its bottom ones.
                        let first = (u16::from(m.first_tile) + 2 * sub) & 0xFF;
                        a.op(format!("ld bc, ({} << 8) | {first}", sm.cols));
                        a.op("call MapPictureRow16");
                    }
                }
            }
            crate::map_data::bank_out(a);
            if m.edits.is_some() {
                a.op(format!("ld a, {h}"));
                a.op("call MapPictureEdits");
            }
            a.op("ret");
        }
    }
}
