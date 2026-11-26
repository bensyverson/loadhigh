//! What a test reads beside a companion that the record does not carry
//! (companion.rs ▸ [`Observation`]): `shown`, `played` and a map cell
//! read as its condition is judged, logged in `World::observed` while the
//! harness judges (it is None while a tick runs, so game code logs
//! nothing); and the forms of the statements only the ROM judges, its
//! measurements and `screen`.

use ldh_ir::ast::{AssetId, BinaryOp, BuiltinValue, Expr, ExprKind, Mask, Name};
use ldh_tables::BinOp;

use crate::companion::{Cmp, LineRead, Measure, Observation};
use crate::memory::World;
use crate::model::Model;
use crate::screen::Cell;

fn log(world: &mut World<'_>, o: Observation) {
    if let Some(list) = world.observed.as_mut() {
        list.push(o);
    }
}

/// `shown(glyphs)` read, answering `value`.
pub(crate) fn shown(model: &Model<'_>, world: &mut World<'_>, glyphs: &[char], value: bool) {
    if world.observed.is_none() {
        return;
    }
    let rows = crate::screen::visible_rows(model, world)
        .into_iter()
        .map(|(_, r)| r)
        .collect();
    let text = glyphs.iter().collect();
    log(world, Observation::Shown { text, rows, value });
}

/// `played(sfx)` read, answering `value`.
pub(crate) fn played(model: &Model<'_>, world: &mut World<'_>, sfx: AssetId, value: bool) {
    if world.observed.is_none() {
        return;
    }
    let name = model.typed.assets[sfx.index()].name.clone();
    log(world, Observation::Played { sfx: name, value });
}

/// A map cell read by `tile_at` or `props_at`, holding tile kind `kind`.
pub(crate) fn tile(
    model: &Model<'_>,
    world: &mut World<'_>,
    map: AssetId,
    cell: (i64, i64),
    kind: u16,
) {
    let (Ok(col), Ok(row)) = (u16::try_from(cell.0), u16::try_from(cell.1)) else {
        return;
    };
    let map = model.typed.assets[map.index()].name.clone();
    log(
        world,
        Observation::Tile {
            map,
            col,
            row,
            kind,
        },
    );
}

/// A line read (`scroll_x_at`, `scroll_y_at`, `show_at`) of screen line
/// `line`, answering `value`.
pub(crate) fn line(world: &mut World<'_>, read: LineRead, line: u8, value: u8) {
    log(world, Observation::Line { read, line, value });
}

/// `screen`'s cells: every screen row's, but the fixed layer's when it
/// masks `hud`, each with what the interpreter's screen holds there. A
/// sprite covers no cell, so `sprites` masks nothing here.
pub(crate) fn screen_cells(
    model: &Model<'_>,
    world: &World<'_>,
    masks: &[Mask],
) -> Vec<(u16, Option<Cell>)> {
    let hud = masks.contains(&Mask::Hud);
    crate::screen::visible_rows(model, world)
        .into_iter()
        .filter(|(fixed, _)| !(hud && *fixed))
        .flat_map(|(_, row)| row)
        .flatten()
        .map(|a| (a, world.screen.cell(Some(a))))
        .collect()
}

/// A condition only the ROM judges in the one form it judges: `lag` or
/// `tear` compared with a value that reads no measurement, either way
/// round: the measurement, the operator, the other side and whether the
/// measurement is on the left.
pub fn measure_form(cond: &Expr) -> Option<(Measure, Cmp, &Expr, bool)> {
    let ExprKind::Binary { op, lhs, rhs, .. } = &cond.kind else {
        return None;
    };
    let BinaryOp::Arith(op) = op else {
        return None;
    };
    let cmp = match op {
        BinOp::Eq => Cmp::Eq,
        BinOp::Ne => Cmp::Ne,
        BinOp::Lt => Cmp::Lt,
        BinOp::Le => Cmp::Le,
        BinOp::Gt => Cmp::Gt,
        BinOp::Ge => Cmp::Ge,
        _ => return None,
    };
    let which = |e: &Expr| match e.kind {
        ExprKind::Name(Name::Builtin(BuiltinValue::Lag)) => Some(Measure::Lag),
        ExprKind::Name(Name::Builtin(BuiltinValue::Tear)) => Some(Measure::Tear),
        _ => None,
    };
    let (m, other, left) = match (which(lhs), which(rhs)) {
        (Some(m), None) => (m, &**rhs, true),
        (None, Some(m)) => (m, &**lhs, false),
        _ => return None,
    };
    (!crate::harness_show::reads_rom_only(other)).then_some((m, cmp, other, left))
}
