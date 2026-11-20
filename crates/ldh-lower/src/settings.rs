//! A scene's settings (03 ▸ Scenes): `map` is lowered (scene_maps.rs),
//! `voices` (voices.rs), `sprites cycle` (sprite_cycle.rs), `raster`
//! (raster.rs), and `hud` and `messages`, the fixed layer's rows the
//! window shows in segments (text_box.rs ▸ windows; 04 §7, 06 ▸ Window and
//! sprites at a split). A scene that names a band and shows a fixed layer
//! is refused by name rather than built: the window's splits and the
//! bands' entries would share one STAT schedule, which ldh-gb raster.asm
//! does not merge yet.

use ldh_ir::ast::SceneSetting;

use crate::LowerError;
use crate::model::Model;

/// Refuses the first scene whose settings the backend does not build.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    for &s in &m.scenes {
        let d = &m.p.scenes[s.index()];
        let has = |f: fn(&SceneSetting) -> bool| d.settings.iter().any(f);
        let bands = has(|x| matches!(x, SceneSetting::Raster(_)));
        let window = has(|x| matches!(x, SceneSetting::Hud { .. } | SceneSetting::Messages { .. }));
        if bands && window {
            return Err(LowerError::Unsupported {
                what: "a scene with both a `raster` and a `hud` or `messages` box".into(),
                at: m.at(&d.origin),
            });
        }
    }
    Ok(())
}
