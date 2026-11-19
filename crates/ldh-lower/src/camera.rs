//! `camera` on the ROM (04 §7 ▸ Camera; leaf hvUY9C): a `v2` of `px` in
//! work RAM, kept only when code the trails reach names it, so a program
//! that never does lays out and emits as it did before. Each write is
//! followed by [`Op::CameraClamp`](ldh_ir::lir::Op::CameraClamp), which
//! holds each axis between 0 and the bound the scene's start stores: the
//! shown map's size less the screen's, or the hardware background map's
//! in a scene with no map, as the interpreter's view.rs ▸ clamp_camera
//! holds it. A map past the hardware map is the camera streamer's, which
//! the backend does not build.

use ldh_ir::ast::{self, AssetData, BuiltinValue, ExprKind, Name, PlaceBase, StmtKind};
use ldh_ir::lir;
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;
use crate::reach::{expr_children, stmt_roots, visit_reach};
use crate::scene_maps::Shown;
use crate::statics::{Slot, root_leaves};

/// The camera's 6 bytes: x, then y, each a `px` (3 bytes).
pub(crate) const CAMERA: &str = "wCamera";
/// The showing scene's bound: x, then y, each a `u16` of whole pixels.
pub(crate) const CAMERA_MAX: &str = "wCamMax";

/// Whether `place` is `camera` or a part of it.
pub(crate) fn is_camera(place: &ast::Place) -> bool {
    matches!(
        place.base,
        PlaceBase::Name(Name::Builtin(BuiltinValue::Camera))
    )
}

/// The camera's place among the program words, made by `word` (a name
/// and a size to an address), when code names it; no words otherwise, so
/// no other program's addresses move. x, then y, each a `px`.
pub(crate) fn place(m: &Model<'_>, word: &mut dyn FnMut(String, u16) -> u16) -> Option<Slot> {
    named(m).then(|| {
        let offset = word(CAMERA.to_owned(), 6);
        word(CAMERA_MAX.to_owned(), 4);
        Slot {
            offset,
            leaves: root_leaves(ast::RootField::Pos),
        }
    })
}

/// Whether code the trails reach names `camera`, in a statement's own
/// expressions or as an assignment's place. A name this misses (in a
/// place's index, say) finds no camera kept and is refused where it is
/// lowered, so a miss never builds a program that reads stale bytes.
fn named(m: &Model<'_>) -> bool {
    let mut found = false;
    for t in m
        .kind_trails
        .iter()
        .chain(&m.scene_trails)
        .flatten()
        .filter(|t| !t.is_branch())
    {
        visit_reach(m.p, t.block, &mut |s| {
            if found {
                return;
            }
            found = matches!(&s.kind, StmtKind::Assign { place, .. } if is_camera(place))
                || stmt_roots(s).into_iter().any(names);
        });
        if found {
            break;
        }
    }
    found
}

fn names(e: &ast::Expr) -> bool {
    matches!(e.kind, ExprKind::Name(Name::Builtin(BuiltinValue::Camera)))
        || expr_children(e).into_iter().any(names)
}

/// The camera's bounds: each map's by handle, and a scene with no map's.
/// Refuses a scene showing a map past the hardware map.
pub(crate) fn camera(
    m: &Model<'_>,
    profile: &Profile,
    shown: &[Option<Shown<'_>>],
) -> Result<lir::Camera, LowerError> {
    let s = profile.screen;
    let hw = (
        u32::from(profile.maps.width_tiles) * u32::from(s.tile_px),
        u32::from(profile.maps.height_tiles) * u32::from(s.tile_px),
    );
    let bound = |size: u32, screen: u16| size.saturating_sub(u32::from(screen)) as u16;
    let px = |map: &ast::MapData| {
        let cell = u32::from(map.cell);
        let w = map.rows.first().map_or(0, Vec::len) as u32 * cell;
        (w, map.rows.len() as u32 * cell)
    };
    for (si, sh) in shown.iter().enumerate() {
        let Some(sh) = sh else { continue };
        for &a in &sh.maps {
            let AssetData::Map(map) = &m.p.assets[a.index()].data else {
                continue;
            };
            let (w, h) = px(map);
            if w > hw.0 || h > hw.1 {
                let at = m.p.scenes[m.scenes[si].index()]
                    .settings
                    .iter()
                    .find_map(|x| match x {
                        ast::SceneSetting::Map(e) => Some(m.at(&e.origin)),
                        _ => None,
                    })
                    .unwrap_or_default();
                return Err(LowerError::Unsupported {
                    what: "a camera over a map larger than the hardware's (the camera streamer's)"
                        .into(),
                    at,
                });
            }
        }
    }
    // A map no scene shows (read only by `tile_at`) keeps a bound no
    // scene's start stores; past the hardware map, the hardware map's.
    let map_max =
        m.p.assets
            .iter()
            .filter_map(|d| match &d.data {
                AssetData::Map(map) => {
                    let (w, h) = px(map);
                    Some([
                        bound(w.min(hw.0), s.width_px()),
                        bound(h.min(hw.1), s.height_px()),
                    ])
                }
                _ => None,
            })
            .collect();
    Ok(lir::Camera {
        map_max,
        bare_max: [bound(hw.0, s.width_px()), bound(hw.1, s.height_px())],
    })
}
