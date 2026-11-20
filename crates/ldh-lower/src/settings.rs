//! A scene's settings (03 ▸ Scenes): `map` is lowered (scene_maps.rs),
//! `voices` (voices.rs), and `hud` and `messages`, the fixed layer's rows
//! the window shows in segments (text_box.rs ▸ windows; 04 §7, 06 ▸
//! Window and sprites at a split); every other is refused by name rather
//! than dropped, which would build a ROM that agrees with nothing.

use ldh_ir::ast::SceneSetting;

use crate::LowerError;
use crate::model::Model;

/// Refuses the first unbuilt scene setting of the program's scenes.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    for &s in &m.scenes {
        let d = &m.p.scenes[s.index()];
        let what = d.settings.iter().find_map(|s| match s {
            SceneSetting::SpritesCycle { .. } => Some("a scene's `sprites cycle`"),
            SceneSetting::Raster(_) => Some("a scene's `raster`"),
            SceneSetting::Map(_)
            | SceneSetting::Voices(_)
            | SceneSetting::Hud { .. }
            | SceneSetting::Messages { .. } => None,
        });
        if let Some(what) = what {
            return Err(LowerError::Unsupported {
                what: what.into(),
                at: m.at(&d.origin),
            });
        }
    }
    Ok(())
}
