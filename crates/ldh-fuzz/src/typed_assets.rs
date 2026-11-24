//! Property (2) for an asset's run-time data (leaf JOXGM2; ldh-ir
//! `AssetData`): every index it holds names something that exists, as a
//! type must name a declaration. A sprite's animation frames are its
//! members and its animations are one per name; a tileset's properties are
//! `TileProps` fields over its own kinds; a map's tileset is a tileset, its
//! rows are of one width and their kinds the tileset's, and each legend
//! spawn stands on a cell and names a kind, a pool of that kind, and for
//! each argument a field of that kind, its value of the field's type.

use ldh_ir::ast::{AssetData, AssetDecl, AssetKind, MapData, Spawn, SpawnTarget, Spawned};

use crate::typed_ast::Walk;

pub(crate) const ASSET: &str = "asset data naming no member, kind or pool";

impl Walk<'_> {
    /// Each asset's data, checked.
    pub(crate) fn assets(&mut self) {
        let p = self.program;
        for a in &p.assets {
            if let Some(what) = asset_fault(p, a) {
                self.report(ASSET, &a.origin, what);
            }
            // A legend spawn's arguments are a spawn statement's.
            if let AssetData::Map(m) = &a.data {
                for s in &m.spawns {
                    self.spawn(&Spawn {
                        kind: Spawned::Kind(s.kind),
                        into: s.pool.map_or(SpawnTarget::Single, SpawnTarget::Pool),
                        args: s.args.clone(),
                    });
                }
            }
        }
    }
}

/// What in `a`'s data names nothing, if anything does.
fn asset_fault(p: &ldh_ir::ast::Program, a: &AssetDecl) -> Option<String> {
    let member = |k: u16, of: &AssetDecl| usize::from(k) < of.members.len();
    match &a.data {
        AssetData::None => None,
        AssetData::Picture { .. }
        | AssetData::Canvas { .. }
        | AssetData::Font { .. }
        | AssetData::Tone(_)
        | AssetData::Palette { .. }
        // A pin holds a color and a shade, no index into anything.
        | AssetData::ShadePin { .. } => None,
        AssetData::AnimTiles(t) => {
            let Some(set) = p.assets.get(t.tileset.index()) else {
                return Some(format!("tileset {}", t.tileset.index()));
            };
            t.lists
                .iter()
                .flatten()
                .find(|k| !member(**k, set))
                .map(|k| format!("kind {k} of {}", set.members.len()))
        }
        AssetData::Sprite { anims, .. } => {
            if anims.len() != a.anims.len() {
                return Some(format!(
                    "{} animations for {} names",
                    anims.len(),
                    a.anims.len()
                ));
            }
            let bad = anims
                .iter()
                .flat_map(|x| &x.frames)
                .find(|f| !member(**f, a));
            bad.map(|f| format!("frame {f} of {}", a.members.len()))
        }
        AssetData::Tiles { props } => props.iter().find_map(|t| {
            if t.prop.index() >= p.tile_props.len() {
                return Some(format!("property {}", t.prop.index()));
            }
            t.kinds
                .iter()
                .find(|k| !member(**k, a))
                .map(|k| format!("kind {k} of {}", a.members.len()))
        }),
        AssetData::Map(m) => map_fault(p, m),
    }
}

fn map_fault(p: &ldh_ir::ast::Program, m: &MapData) -> Option<String> {
    let Some(set) = p
        .assets
        .get(m.tileset.index())
        .filter(|s| s.kind == AssetKind::Tiles)
    else {
        return Some(format!("tileset {}", m.tileset.index()));
    };
    let width = m.rows.first().map_or(0, Vec::len);
    if m.rows.iter().any(|r| r.len() != width) {
        return Some("rows of two widths".into());
    }
    if let Some(k) = m
        .rows
        .iter()
        .flatten()
        .flatten()
        .find(|k| usize::from(**k) >= set.members.len())
    {
        return Some(format!("kind {k} of {}", set.members.len()));
    }
    m.spawns.iter().find_map(|s| {
        let on_map = usize::from(s.row) < m.rows.len() && usize::from(s.col) < width;
        let kind = s.kind.index() < p.kinds.len();
        let pool = s
            .pool
            .is_none_or(|q| p.pools.get(q.index()).is_some_and(|q| q.kind == s.kind));
        let fields = p.kinds.get(s.kind.index()).map_or(0, |k| k.fields.len());
        let args = s.args.iter().all(|a| a.field.index() < fields);
        (!(on_map && kind && pool && args)).then(|| format!("spawn at r{}c{}", s.row, s.col))
    })
}
