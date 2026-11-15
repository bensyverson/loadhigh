//! What a scene's settings declare of the fixed layer, and the layer a
//! text with no `on` draws on there (04 §7 ▸ `hud`): read alike by the
//! checker and the interpreter.

use super::decl::{Edge, SceneSetting};
use super::stmt::Layer;

/// What a scene's `settings` declare of the fixed layer (04 §7 ▸ `hud`):
/// its HUDs' rows, its message box, and a top HUD's overlay, which the
/// checker and the interpreter read alike (rulings ▸ Eighty-ninth round 1,
/// question 570); ldh-target's `FixedLayer::rows` makes them rows.
pub fn fixed_layer(settings: &[SceneSetting]) -> ldh_target::FixedLayer {
    let mut layer = ldh_target::FixedLayer::default();
    for s in settings {
        match *s {
            SceneSetting::Hud {
                edge: Edge::Top,
                rows,
                overlay,
            } => {
                layer.hud_top = rows;
                layer.overlay = layer.overlay.or(overlay);
            }
            SceneSetting::Hud {
                edge: Edge::Bottom,
                rows,
                ..
            } => layer.hud_bottom = rows,
            SceneSetting::Messages { rows, at_row, .. } => layer.messages = Some((at_row, rows)),
            _ => {}
        }
    }
    layer
}

/// The layer a text with no `on` draws on in a scene with `settings`: the
/// fixed layer when it declares one (a `hud` or `messages`), else the
/// background (04 §7).
pub fn default_text_layer(settings: &[SceneSetting]) -> Layer {
    let fixed = settings
        .iter()
        .any(|s| matches!(s, SceneSetting::Hud { .. } | SceneSetting::Messages { .. }));
    if fixed { Layer::Fixed } else { Layer::Bg }
}
