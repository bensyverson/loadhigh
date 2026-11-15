//! A scene's settings (03 ▸ Scenes): none is lowered yet, so each is
//! refused by name rather than dropped, which would build a ROM that
//! shows no map or HUD and agrees with nothing.

use ldh_ir::ast::SceneSetting;

use crate::LowerError;
use crate::model::Model;

/// Refuses the first scene setting of the program's scenes.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    for &s in &m.scenes {
        let d = &m.p.scenes[s.index()];
        if let Some(setting) = d.settings.first() {
            let what = match setting {
                SceneSetting::Map(_) => "a scene's `map` (maps and the camera are not built)",
                SceneSetting::Hud { .. } => "a scene's `hud` (the window split is not built)",
                SceneSetting::Messages { .. } => "a scene's `messages`",
                SceneSetting::SpritesCycle { .. } => "a scene's `sprites cycle`",
                SceneSetting::Voices(_) => "a scene's `voices`",
                SceneSetting::Raster(_) => "a scene's `raster`",
            };
            return Err(LowerError::Unsupported {
                what: what.into(),
                at: m.at(&d.origin),
            });
        }
    }
    Ok(())
}
