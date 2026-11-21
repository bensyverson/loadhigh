//! L-HARDCODED-MAP (08 ▸ Lint catalog; topdown/T:153): an actor that
//! names a map itself (`tile_at(level1, …)`) reads that map in whichever
//! scene it is live in, where the scene's current map is meant.
//!
//! Reach: every use of a map by name in an actor's own code (its script,
//! handlers and guards), at the name. Not judged: a scene's code, which
//! knows the map it shows; a callable's, which the caller may have
//! chosen; and a test's. A bare `map` is the scene's only inside a
//! scene's body (D-MAP-OUTSIDE-SCENE), and `Level.map` is refused in an
//! actor another scene can hold (D-SCENE-NOT-CURRENT), so the remedy is a
//! parameter the scene passes `map` to (08 Revision 1101). Flagged only where a
//! scene that can hold the actor (ldh-ir spawns.rs ▸ `scene_spawns`, the
//! walk W-KIND-NEVER-SPAWNED reads) shows another map, the case where the
//! named map is not the current one; so the platformer's one `level` is
//! not flagged.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetId, AssetKind, Expr, ExprKind, KindId, Name, SceneId, SceneSetting};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

struct Maps<'a, 'c> {
    cx: &'c Ctx<'a>,
    found: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Maps<'a, '_> {
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Name(Name::Asset(id)) = e.kind
            && self
                .cx
                .typed
                .assets
                .get(id.0 as usize)
                .is_some_and(|a| a.kind == AssetKind::Map)
        {
            self.found.push(e);
        }
    }
}

/// What each scene shows and can hold, computed once for the program: a
/// use asks it, so the time stays linear in the uses.
struct Scenes {
    /// Per scene that shows a map: the maps it names (`None` where the
    /// setting is no plain name) and, by kind, whether it can hold one.
    shown: Vec<(Vec<Option<AssetId>>, Vec<bool>)>,
    memo: HashMap<(KindId, AssetId), bool>,
}

impl Scenes {
    fn new(cx: &Ctx<'_>) -> Self {
        let spawns = ldh_ir::spawns::Spawns::new(cx.typed);
        let shown = cx
            .typed
            .scenes
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let maps: Vec<Option<AssetId>> = s
                    .settings
                    .iter()
                    .filter_map(|setting| match setting {
                        SceneSetting::Map(e) => Some(match e.kind {
                            ExprKind::Name(Name::Asset(m)) => Some(m),
                            _ => None,
                        }),
                        _ => None,
                    })
                    .collect();
                if maps.is_empty() {
                    return None;
                }
                let mut holds = vec![false; cx.typed.kinds.len()];
                for sp in spawns.scene(SceneId(i as u32)) {
                    holds[sp.kind.index()] = true;
                }
                Some((maps, holds))
            })
            .collect();
        Scenes {
            shown,
            memo: HashMap::new(),
        }
    }

    /// Whether a scene that can hold an actor of `kind` shows a map other
    /// than `id`: only there is the named map not the current one.
    fn elsewhere(&mut self, kind: KindId, id: AssetId) -> bool {
        *self.memo.entry((kind, id)).or_insert_with(|| {
            self.shown
                .iter()
                .any(|(maps, holds)| holds[kind.index()] && maps.iter().any(|m| *m != Some(id)))
        })
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut scenes = Scenes::new(cx);
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let Owner::Kind(kind) = u.owner else {
            continue;
        };
        let mut maps = Maps {
            cx,
            found: Vec::new(),
        };
        walk::unit(&u, &mut maps);
        for e in maps.found {
            if !cx.own(e.origin) {
                continue;
            }
            let ExprKind::Name(Name::Asset(id)) = e.kind else {
                continue;
            };
            if !scenes.elsewhere(kind, id) {
                continue;
            }
            let map = &cx.typed.assets[id.0 as usize].name;
            let line = cx.line(e.origin).to_string();
            out.push(
                cx.diag(
                    Code::HardcodedMap,
                    e.origin,
                    &[("owner", &u.owner_label), ("map", map), ("line", &line)],
                )
                .with_item(u.label.clone()),
            );
        }
    }
    out
}
