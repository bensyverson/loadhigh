//! What a scene declares of the fixed layer, read from its settings in the
//! CST, for D-WRITES-EXCEED-BUDGET's size of `clear(fixed)` (rulings ▸
//! Eighty-eighth round 7 (c), question 520 (c)): its `hud`, a top HUD's
//! `overlay` (rulings ▸ Eighty-ninth round 1, question 570 (c)) and its
//! `messages` box. The elaborator reads the same settings into the typed
//! AST, its overlay through [`overlay_rows`], and the interpreter reads
//! them there (ldh_ir::ast::fixed_layer); which rows that makes is
//! ldh-target's `FixedLayer::rows`, shared by all.

use ldh_syntax::ast::{HudOverlay, Item, ItemKind};
use ldh_target::FixedLayer;

use crate::expr::parse_int;
use crate::program::CheckedProgram;

/// Scene `scene`'s fixed layer; None for a name no scene has. It reads
/// only the scene's settings, never its bodies.
pub(super) fn of_scene(program: &CheckedProgram<'_>, scene: &str) -> Option<FixedLayer> {
    program.files.iter().find_map(|parse| {
        let item = parse
            .file()
            .items()
            .find(|i| i.kind == ItemKind::Scene && i.name().is_some_and(|n| n.text == scene))?;
        Some(layer_of(&item))
    })
}

fn layer_of(item: &Item<'_>) -> FixedLayer {
    let mut layer = FixedLayer::default();
    let byte = |t: Option<&str>| t.and_then(parse_int).and_then(|v| u8::try_from(v).ok());
    for hud in item.hud_settings() {
        let rows = byte(hud.rows()).unwrap_or(0);
        match hud.edge().map(|w| w.text) {
            Some("top") => layer.hud_top = rows,
            Some("bottom") => layer.hud_bottom = rows,
            _ => {}
        }
        if layer.overlay.is_none() {
            layer.overlay = hud.overlays().next().and_then(overlay_rows);
        }
    }
    for m in item.messages_settings() {
        if let (Some(rows), Some(at_row)) = (byte(m.rows()), byte(m.at_row())) {
            layer.messages = Some((at_row, rows));
        }
    }
    layer
}

/// `overlay A` or `overlay A..B` as (first row, rows): `A..B` is rows A to
/// B − 1, as a band's `lines A..B`; None for no row, or rows past a `u8`.
pub(crate) fn overlay_rows(o: HudOverlay<'_>) -> Option<(u8, u8)> {
    let first = parse_int(o.first()?)?;
    let end = match o.end() {
        Some(e) => parse_int(e)?,
        None => first + 1,
    };
    let rows = u8::try_from(end.checked_sub(first)?).ok()?;
    (rows > 0).then_some((u8::try_from(first).ok()?, rows))
}
