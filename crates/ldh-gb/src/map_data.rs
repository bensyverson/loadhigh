//! A map's bytes in the ROM (patterns.md Errata 20, 168): the map table,
//! each map's descriptor, row table, cells and flag table, and in a banked
//! game the bank byte each map's reads switch in, and the switch a read
//! in ROM0 code makes in place.

use ldh_ir::lir::{Map, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::maps::any_edits;

/// The map table, and each map's descriptor, rows, cells and flags. In a
/// banked program (question 753 (a); patterns.md Errata 168) each map's
/// rows and cells are a section of their own, a unit the plan places, and
/// `MapBanks` beside the table holds each map's bank by handle, which
/// every read switches in (maps.asm ▸ MapBankIn); the table, descriptors
/// and flag tables stay in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if p.maps.is_empty() {
        return Ok(());
    }
    let banked = a.bank.banked();
    a.section(file, 1, "map table", "ROM0");
    a.label("MapTable:");
    let list: Vec<String> = (0..p.maps.len()).map(|h| format!("MapDesc{h}")).collect();
    a.op(format!("dw {}", list.join(", ")));
    if banked {
        a.label("MapBanks:");
        let list: Vec<String> = (0..p.maps.len())
            .map(|h| format!("BANK(MapRows{h})"))
            .collect();
        a.op(format!("db {}", list.join(", ")));
    }
    for (h, m) in p.maps.iter().enumerate() {
        if m.cells.len() != usize::from(m.width) * usize::from(m.height) {
            return Err(EmitError::Lir(format!("map `{}`'s cells", m.name)));
        }
        let shown = p
            .scenes
            .iter()
            .filter_map(|s| s.map.as_ref())
            .flat_map(|s| &s.options)
            .find(|s| usize::from(s.map) == h);
        if shown.is_some_and(|s| s.stride != 32) {
            return Err(EmitError::NoRow("a hardware map not 32 cells wide".into()));
        }
        a.label(format!("MapDesc{h}:"));
        a.op(format!("db {}, {}, HIGH(MapFlags{h})", m.width, m.height));
        a.op(format!("dw MapRows{h}"));
        a.op(format!("db {}", m.first_tile));
        a.op(format!("dw {}", hex(shown.map_or(0, |s| s.at))));
        if any_edits(p) {
            let (n, log) = m.edits.map_or((0, 0), |l| (l.capacity, l.at));
            a.op(format!("db {n}"));
            a.op(format!("dw {}", hex(log)));
            // The cell's tiles a side, for the log's queue (maps.asm ▸
            // MapEditQueue).
            a.op(format!("db {}", m.tiles));
        }
        if !banked {
            cells(a, h, m);
        }
    }
    if banked {
        for (h, m) in p.maps.iter().enumerate() {
            let owner = format!("map cells {h}");
            a.unit_section((file, 1, &owner), "ROM0", crate::banks::Unit::Map(h));
            cells(a, h, m);
        }
    }
    // Maps with no tileprops share one aligned zero page in ROM0 instead of
    // reserving a 256-byte aligned page per map.
    let zero_maps: Vec<usize> = p
        .maps
        .iter()
        .enumerate()
        .filter(|(_, m)| m.props.iter().all(|&b| b == 0))
        .map(|(h, _)| h)
        .collect();
    if !zero_maps.is_empty() {
        let len = zero_maps
            .iter()
            .map(|&h| p.maps[h].props.len())
            .max()
            .unwrap_or(0);
        a.section(file, 1, "map flags zero", "ROM0, ALIGN[8]");
        for &h in &zero_maps {
            a.label(format!("MapFlags{h}:"));
        }
        let bytes = vec!["$00"; len];
        a.op(format!("db {}", bytes.join(", ")));
    }
    for (h, m) in p.maps.iter().enumerate() {
        if m.props.iter().all(|&b| b == 0) {
            continue;
        }
        a.section(file, 1, &format!("map flags {h}"), "ROM0, ALIGN[8]");
        a.label(format!("MapFlags{h}:"));
        let bytes: Vec<String> = m.props.iter().map(|b| format!("${b:02X}")).collect();
        a.op(format!("db {}", bytes.join(", ")));
    }
    Ok(())
}

/// Map `h`'s row table and its cells.
fn cells(a: &mut Asm, h: usize, m: &Map) {
    a.label(format!("MapRows{h}:"));
    for r in 0..u16::from(m.height) {
        let at = r * u16::from(m.width);
        match m.shadow {
            Some(s) => a.op(format!("dw {}", hex(s + at))),
            None => a.op(format!("dw MapCells{h} + {at}")),
        }
    }
    a.label(format!("MapCells{h}:"));
    for row in m.cells.chunks(usize::from(m.width).max(1)) {
        let bytes: Vec<String> = row.iter().map(|b| b.to_string()).collect();
        a.op(format!("db {}", bytes.join(", ")));
    }
}

/// In a banked program, map `h`'s bank switched in, the caller's pushed
/// (patterns.md Errata 168); nothing in an unbanked one. Only for code in
/// ROM0 (a scene start, the picture, a seamless draw): code in a
/// switchable bank would switch itself out. A and the flags clobbered.
pub(crate) fn bank_in(a: &mut Asm, h: usize) {
    if !a.bank.banked() {
        return;
    }
    a.op("ldh a, [hCurBank]");
    a.op("push af");
    a.op(format!("ld a, BANK(MapRows{h})"));
    a.op("ldh [hCurBank], a");
    a.op("ld [rROMB0], a");
}

/// The caller's bank, pushed by [`bank_in`], mapped again; A kept, in C
/// as it goes. Nothing in an unbanked program.
pub(crate) fn bank_out(a: &mut Asm) {
    if !a.bank.banked() {
        return;
    }
    a.op("ld c, a");
    a.op("pop af");
    a.op("ldh [hCurBank], a");
    a.op("ld [rROMB0], a");
    a.op("ld a, c");
}
