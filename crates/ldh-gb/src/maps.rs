//! Maps (patterns.md Errata 20; their bytes are map_data.rs's): the
//! equates maps.asm reads; `props_at` and `tile_at` as calls of
//! maps.asm's routines; and a scene's `map` setting, its shadow loaded and
//! legend spawns made at the scene's start, and its picture drawn when the
//! display is off before the scene's first tick (runtime.asm ▸ MainLoop's
//! `.off`, after the old scene's queued writes land, as the interpreter's
//! `cut_draw` lands it, unqueued).

use ldh_ir::lir::{Operand, Program, SceneMap, ShownMap};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};
use crate::map_settile::{any_ring_ram, has_settile16, ring_ram, settiles};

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
    if p.maps.iter().any(|m| m.edits.is_some() && m.tiles == 2) {
        a.op("DEF EDITS16 EQU 1");
    }
    if any_ring_ram(p) && settiles(p).next().is_some() {
        a.op("DEF RINGRAM EQU 1");
        if p.maps
            .iter()
            .enumerate()
            .any(|(h, m)| ring_ram(p, h) && m.tiles == 2)
        {
            a.op("DEF RINGRAM16 EQU 1");
        }
    }
    if p.memory.symbol(HIDDEN).is_some() {
        a.op("DEF MAP_HIDE EQU 1");
    }
    if a.bank.banked() {
        // Each map read switches the map's bank in (maps.asm ▸ MapBankIn).
        a.op("DEF MAP_BANKS EQU 1");
    }
    Ok(())
}

/// The byte set while a scene's field defaults run, no map yet shown, so
/// that no write of theirs is queued (ldh-interp assets.rs ▸ queue_cell);
/// the lowering places it only where a default can write a map.
const HIDDEN: &str = "wMapHidden";

/// `wMapHidden` set to `hidden`, where the program has it; `A` dies.
pub(crate) fn hide(a: &mut Asm, p: &Program, hidden: bool) {
    if p.memory.symbol(HIDDEN).is_none() {
        return;
    }
    a.op(if hidden { "ld a, 1" } else { "xor a" });
    a.op(format!("ld [{HIDDEN}], a"));
}

/// Whether some map keeps an `edits N` log (maps.asm ▸ MapPatch).
pub(crate) fn any_edits(p: &Program) -> bool {
    p.maps.iter().any(|m| m.edits.is_some())
}

/// Whether map handle `map` is a constant naming a map with a log.
pub(crate) fn logs(p: &Program, map: &Operand) -> bool {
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
pub(crate) fn cell16(p: &Program, h: i64) -> bool {
    cell16_maps(p).any(|m| i64::from(m) == h)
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

/// Scene `si`'s map at its start, after its record: each `ram` shadow it
/// can show loaded from ROM, the option its index picks (patterns.md
/// Errata 36), its handle into `wMapShown` when the map is chosen, then each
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
    // Every option's, so that each reads as its data until written, as the
    // interpreter's scene start leaves it.
    load_shadows(a, p, shown)?;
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

/// Scene `si`'s `ram` maps' shadows loaded before its computed defaults
/// run, which read the maps' data (ldh-interp lifecycle.rs ▸ start_scene
/// drops every shadow before the fields). [`scene_start`] loads them
/// again, so a `settile` a default runs is gone (ldh-interp assets.rs ▸
/// start_settings).
pub(crate) fn shadow_before_defaults(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    match &p.scenes[si].map {
        Some(shown) => load_shadows(a, p, shown),
        None => Ok(()),
    }
}

/// The shadow of each map `shown` can show, once each.
fn load_shadows(a: &mut Asm, p: &Program, shown: &ShownMap) -> Result<(), EmitError> {
    for (i, o) in shown.options.iter().enumerate() {
        if shown.options[..i].iter().all(|e| e.map != o.map) {
            load_shadow(a, p, usize::from(o.map))?;
        }
    }
    Ok(())
}

/// Before the computed starts run: each `ram` shadow outside the scene
/// union loaded, since a start reads a map as its data, no scene having
/// started (ldh-interp reads the data of a map never loaded). The
/// lowering places every shadow a start can read there.
pub(crate) fn shadows_at_power_on(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    for (h, m) in p.maps.iter().enumerate() {
        if m.shadow.is_some_and(|s| s < p.memory.union_start) {
            load_shadow(a, p, h)?;
        }
    }
    Ok(())
}

/// Map `h`'s shadow, if it has one, copied from its ROM cells.
fn load_shadow(a: &mut Asm, p: &Program, h: usize) -> Result<(), EmitError> {
    let m = p
        .maps
        .get(h)
        .ok_or_else(|| EmitError::Lir(format!("no map {h}")))?;
    if let Some(shadow) = m.shadow {
        a.op("push de");
        crate::map_data::bank_in(a, h);
        crate::scene_start::copy(a, &format!("MapCells{h}"), shadow, m.cells.len());
        crate::map_data::bank_out(a);
        a.op("pop de");
    }
    Ok(())
}

/// One option's start: the picture's flag, its spawns.
fn option_start(
    a: &mut Asm,
    p: &Program,
    (si, oi): (usize, usize),
    sm: &SceneMap,
) -> Result<(), EmitError> {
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
    if crate::tile_scopes::any(p) {
        // The scene's tilesets, loaded before its map is drawn from them
        // (tile_scopes.asm).
        a.op("call SceneTiles");
    }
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
                a.op(if t == 1 {
                    "call MapPictureEdits"
                } else {
                    "call MapPictureEdits16"
                });
            }
            a.op("ret");
        }
    }
}
