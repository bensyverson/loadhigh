//! A scene's settings (03 ▸ Scenes): `map` is lowered (scene_maps.rs),
//! `voices` (voices.rs), `sprites cycle` (sprite_cycle.rs), `raster`
//! (raster.rs), and `hud` and `messages`, the fixed layer's rows the
//! window shows in segments (text_box.rs ▸ windows; 04 §7, 06 ▸ Window and
//! sprites at a split). Bands and a window may share a scene or a program:
//! ldh-gb merges the window's splits into the bands' STAT schedule
//! (rulings ▸ Hundred-nineteenth round 1, leaf Z0fLkr).

use ldh_ir::ast::SceneSetting;

use crate::model::Model;

/// ldh-gb hud.asm's words: what a scene start stages for the next frame
/// taken (its index, WY, LCDC and its table's first split), the shown
/// scene's index, and whether its start's window rows are still to blank.
pub(crate) const HUD_WORDS: [(&str, u16); 3] =
    [("wHudNext", 5), ("wHudScene", 1), ("wHudBlank", 1)];

/// Whether some scene shows a window (a `hud` or `messages` box).
pub(crate) fn any_window(m: &Model<'_>) -> bool {
    m.scenes.iter().any(|&s| {
        m.p.scenes[s.index()]
            .settings
            .iter()
            .any(|x| matches!(x, SceneSetting::Hud { .. } | SceneSetting::Messages { .. }))
    })
}
