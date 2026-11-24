//! What the platformer's layout adds to the boundary protocol: `$display`,
//! read after the drain that applies the tick's frame (06 ▸ Trace format),
//! `$measured`, the ROM's counters, and `$scoped`, paths that exist in one
//! scene only (`project/design/trace.md` ▸ Layout file; S0's retired `compare.py`
//! and S2's retired `plat_oracle.py` are the working reference).

use ldh_ir::{Backlog, Display, DisplayField, DisplayRead, FieldType, Measured};
use ldh_tables::Scalar;

use super::plan::{FieldRead, layout, width};
use super::{HarnessError, Symbols};
use crate::scoped_by;

/// One `display` field's read.
#[derive(Clone, Debug)]
pub(super) struct DisplayFieldRead {
    /// Its path in the record: `display.tear`, `display.backlog.visible`.
    pub(super) path: String,
    ty: FieldType,
    pub(super) how: DisplayRead,
    pub(super) at: u16,
}

/// The ROM's counters `$measured` may name, each a u16.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counter {
    /// VBlank handler entries: lag is how far they run ahead of the ticks.
    VBlanks,
    TearUnallowed,
    LcdOff,
}

/// The `display` fields of 06 ▸ Trace format, as `$display` names them.
const DISPLAY_FIELDS: [&str; 6] = [
    "tear",
    "blocked",
    "shown",
    "pending",
    "backlog.visible",
    "backlog.double",
];

pub(super) fn display_field(
    name: &str,
    spec: &DisplayField,
    symbols: &Symbols,
) -> Result<DisplayFieldRead, HarnessError> {
    let path = format!("display.{name}");
    if !DISPLAY_FIELDS.contains(&name) {
        return Err(layout(format!(
            "`$display` names `{path}`, which the record has no place for"
        )));
    }
    if matches!(spec.ty, FieldType::Enum(_)) {
        return Err(layout(format!("`{path}` is an enum; it holds a count")));
    }
    Ok(DisplayFieldRead {
        path,
        ty: spec.ty.clone(),
        how: spec.how,
        at: symbols.resolve(&spec.address)?,
    })
}

pub(super) fn counter(name: &str) -> Result<Counter, HarnessError> {
    match name {
        "vblanks" => Ok(Counter::VBlanks),
        "tear_unallowed" => Ok(Counter::TearUnallowed),
        "lcd_off" => Ok(Counter::LcdOff),
        other => Err(layout(format!(
            "`$measured` names `{other}`; the harness reads vblanks, tear_unallowed and lcd_off"
        ))),
    }
}

/// Checks a `$scoped` entry: it scopes at least one layout field or one
/// `$pools` count, and names one of the `scene` field's scenes.
pub(super) fn check_scoped(
    path: &str,
    scene: &str,
    fields: &[FieldRead],
    pools: &[(String, Vec<String>)],
    canvases: &[String],
) -> Result<(), HarnessError> {
    // `scene` and `ticks` guard every record: scoping either would hide
    // a scene divergence and every scoped path with it (review rv94 F2).
    if let Some(guard) = ["scene", "ticks"].into_iter().find(|g| scoped_by(g, path)) {
        return Err(layout(format!(
            "`$scoped` names `{path}`, which scopes `{guard}`, compared at every record"
        )));
    }
    let counts = pools
        .iter()
        .any(|(n, _)| scoped_by(&format!("pools.{n}"), path));
    let canvas = canvases.iter().any(|c| scoped_by(c, path));
    if !counts && !canvas && !fields.iter().any(|f| scoped_by(&f.path, path)) {
        return Err(layout(format!(
            "`$scoped` names `{path}`, which scopes no field of the layout"
        )));
    }
    let scenes = fields.iter().find_map(|f| match (&f.ty, f.path.as_str()) {
        (FieldType::Enum(members), "scene") => Some(members),
        _ => None,
    });
    match scenes {
        Some(members) if members.iter().any(|m| m == scene) => Ok(()),
        _ => Err(layout(format!(
            "`$scoped` scopes `{path}` to `{scene}`, which the `scene` field does not name"
        ))),
    }
}

impl DisplayFieldRead {
    pub(super) fn width(&self) -> usize {
        width(&self.ty)
    }

    /// The field's value from its bytes, as `how` reads it: `bit3` is the
    /// BG map select, `empty` is kept as the count read (the S3 layer's
    /// records left), compared by emptiness alone (`Scope::empty`).
    fn value(&self, bytes: &[u8]) -> u32 {
        let v = bytes
            .iter()
            .rev()
            .fold(0u32, |acc, &b| (acc << 8) | u32::from(b));
        match self.how {
            DisplayRead::Bit3 => v >> 3 & 1,
            DisplayRead::Exact | DisplayRead::Empty => v,
        }
    }
}

/// The record's `display` from its fields' bytes, unnamed fields 0.
pub(super) fn decode_display(
    fields: &[DisplayFieldRead],
    mut take: impl FnMut(usize) -> Vec<u8>,
) -> Display {
    let mut d = Display {
        backlog: Backlog::default(),
        blocked: 0,
        pending: 0,
        shown: 0,
        tear: 0,
    };
    for f in fields {
        let v = f.value(&take(f.width()));
        match f.path.as_str() {
            "display.tear" => d.tear = v,
            "display.blocked" => d.blocked = v,
            "display.shown" => d.shown = v as u8,
            "display.pending" => d.pending = v as u8,
            "display.backlog.visible" => d.backlog.visible = v,
            _ => d.backlog.double = v,
        }
    }
    d
}

/// The record's `measured` from the counters' u16s. `lag` is this
/// boundary's VBlanks less its tick counter (wrapping at 16 bits), which
/// [`super::run_rom`] makes the run's: the frames lost since its first
/// boundary.
pub(super) fn decode_measured(
    counters: &[(Counter, u16)],
    ticks: u32,
    mut take: impl FnMut(usize) -> Vec<u8>,
) -> Measured {
    let mut m = Measured::default();
    for (c, _) in counters {
        let b = take(2);
        let v = u16::from_le_bytes([b[0], b[1]]);
        match c {
            Counter::VBlanks => m.lag = u32::from(v.wrapping_sub(ticks as u16)),
            Counter::TearUnallowed => m.tear_unallowed = u32::from(v),
            Counter::LcdOff => m.lcd_off = u32::from(v),
        }
    }
    m
}

/// The record's camera axis, `px` raw (256ths, as `ldh_ir::Camera`), from
/// a layout type: one in whole pixels (an integer, as S7's `wCamX`) is
/// shifted up; a `px` or `fx` is raw already (question 452 (d)).
pub(super) fn camera_raw(ty: Scalar, v: i64) -> i64 {
    v << (Scalar::Px.frac() - ty.frac())
}

/// A poke's raw camera value at the layout's type: whole pixels for an
/// integer type, refused when it has a fraction.
pub(super) fn camera_poke(path: &str, ty: Scalar, raw: i64) -> Result<i64, HarnessError> {
    let shift = Scalar::Px.frac() - ty.frac();
    if raw & ((1 << shift) - 1) != 0 {
        return Err(layout(format!(
            "the layout holds `{path}` in whole pixels; the script pokes it {raw}/256 px"
        )));
    }
    Ok(raw >> shift)
}

/// Whether a camera axis may have type `ty`: a number, not a `bool`.
pub(super) fn camera_type(ty: &FieldType) -> bool {
    matches!(ty, FieldType::Scalar(s) if *s != Scalar::Bool)
}
