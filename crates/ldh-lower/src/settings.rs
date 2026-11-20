//! A scene's settings (03 ▸ Scenes): `map` is lowered (scene_maps.rs),
//! `voices` (voices.rs), `hud top N` (the window over the top rows,
//! split at line 8N − 1, 06 ▸ Window and sprites at a split) and
//! `messages` (text_waits.rs ▸ boxes, which refuses the boxes it does not
//! show); every other is refused by name rather than dropped, which would
//! build a ROM that agrees with nothing. So is a `saved` var, whose save
//! record is not built.

use ldh_ir::ast::Edge;

use ldh_ir::ast::SceneSetting;

use crate::LowerError;
use crate::model::Model;

/// Refuses the first unbuilt scene setting of the program's scenes.
pub(crate) fn refuse_unbuilt(m: &Model<'_>) -> Result<(), LowerError> {
    for &s in &m.scenes {
        let d = &m.p.scenes[s.index()];
        if let Some(setting) = d.settings.iter().find(|s| {
            !matches!(
                s,
                SceneSetting::Map(_)
                    | SceneSetting::Voices(_)
                    | SceneSetting::Hud {
                        edge: Edge::Top,
                        overlay: None,
                        ..
                    }
                    | SceneSetting::Messages { .. }
            )
        }) {
            let what = match setting {
                SceneSetting::Map(_) | SceneSetting::Voices(_) => unreachable!("lowered"),
                SceneSetting::Hud {
                    overlay: Some(_), ..
                } => "a scene's `hud … overlay` (a second window segment)",
                SceneSetting::Hud { .. } => "a scene's `hud bottom`",
                SceneSetting::Messages { .. } => "a scene's `messages`",
                SceneSetting::SpritesCycle { .. } => "a scene's `sprites cycle`",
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

/// Refuses the program's first `saved` var in declaration order: the
/// save record (05 ▸ Save/SRAM) is not built, and a `saved` var lowered
/// as an ordinary one would start fresh where the interpreter's
/// `restore` brings it back.
pub(crate) fn refuse_saved(m: &Model<'_>) -> Result<(), LowerError> {
    let first = (m.p.globals.iter().filter(|g| g.saved))
        .min_by_key(|g| (g.origin.file.0, g.origin.span.start));
    match first {
        Some(g) => Err(LowerError::Unsupported {
            what: "a `saved` var (05 ▸ Save/SRAM)".into(),
            at: m.at(&g.origin),
        }),
        None => Ok(()),
    }
}

/// The rows scene `s`'s `hud top N` keeps for the fixed layer; 0 for none.
pub(crate) fn hud_rows(m: &Model<'_>, s: usize) -> u8 {
    m.p.scenes[m.scenes[s].index()]
        .settings
        .iter()
        .find_map(|x| match x {
            SceneSetting::Hud {
                edge: Edge::Top,
                rows,
                overlay: None,
            } => Some(*rows),
            _ => None,
        })
        .unwrap_or(0)
}
