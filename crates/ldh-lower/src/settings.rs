//! A scene's settings (03 ▸ Scenes): `map` is lowered (scene_maps.rs),
//! `voices` (voices.rs), `sprites cycle` (sprite_cycle.rs), `raster`
//! (raster.rs), and `hud` and `messages`, the fixed layer's rows the
//! window shows in segments (text_box.rs ▸ windows; 04 §7, 06 ▸ Window and
//! sprites at a split). Bands and a window are refused by name together,
//! in one scene or in two: the window's splits and the bands' entries
//! both own the STAT vector, which ldh-gb raster.asm does not share yet
//! (leaf Z0fLkr; review rv187 F4).

use ldh_ir::ast::SceneSetting;

use crate::LowerError;
use crate::model::Model;

/// Refuses the first scene whose settings the backend does not build.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    let shows = |s: ldh_ir::ast::SceneId, f: fn(&SceneSetting) -> bool| {
        m.p.scenes[s.index()].settings.iter().any(f)
    };
    let bands = |x: &SceneSetting| matches!(x, SceneSetting::Raster(_));
    let window =
        |x: &SceneSetting| matches!(x, SceneSetting::Hud { .. } | SceneSetting::Messages { .. });
    for &s in &m.scenes {
        if shows(s, bands) && shows(s, window) {
            return Err(LowerError::Unsupported {
                what: "a scene with both a `raster` and a `hud` or `messages` box".into(),
                at: m.at(&m.p.scenes[s.index()].origin),
            });
        }
    }
    let band_scene = m.scenes.iter().copied().find(|&s| shows(s, bands));
    let window_scene = m.scenes.iter().copied().find(|&s| shows(s, window));
    if let (Some(b), Some(w)) = (band_scene, window_scene) {
        return Err(LowerError::Unsupported {
            what: format!(
                "a `raster` band in a program whose scene {} shows a `hud` or `messages` box",
                m.p.scenes[w.index()].name
            ),
            at: m.at(&m.p.scenes[b.index()].origin),
        });
    }
    Ok(())
}
