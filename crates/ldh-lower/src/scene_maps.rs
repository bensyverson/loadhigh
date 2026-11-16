//! A scene's `map` setting (04 §7 ▸ Scene start; 05 ▸ Spawn points in
//! maps; patterns.md Errata 20): the map it shows, the `ram` map's shadow
//! on a page of its scene's arm, and the legend's spawns, each a slot taken
//! as a spawn statement takes one, live at once, its `pos` the cell's top
//! left pixel and its arguments constants. The interpreter's twin is
//! ldh-interp assets.rs ▸ start_settings and legend.rs.

use ldh_ir::ast::{self, AssetData, AssetId, ExprKind, MapCells, Name, RootField, SceneSetting};
use ldh_ir::lir::{LegendSpawn, Operand, SceneMap};
use ldh_tables::Scalar;
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// The map asset scene `si` (walk order) shows, if its `map` setting
/// names one by name; [`shown`] refuses any other value.
pub(crate) fn named<'a>(m: &Model<'a>, si: usize) -> Option<(AssetId, &'a ast::Expr)> {
    let d = &m.p.scenes[m.scenes[si].index()];
    d.settings.iter().find_map(|s| match s {
        SceneSetting::Map(e) => match e.kind {
            ExprKind::Name(Name::Asset(a)) => Some((a, e)),
            _ => None,
        },
        _ => None,
    })
}

fn data<'a>(m: &Model<'a>, a: AssetId) -> Option<&'a ast::MapData> {
    match &m.p.assets.get(a.index())?.data {
        AssetData::Map(d) => Some(d),
        _ => None,
    }
}

/// The map scene `si` shows, refusing what the backend does not build.
pub(crate) fn shown(
    m: &Model<'_>,
    si: usize,
    profile: &Profile,
) -> Result<Option<AssetId>, LowerError> {
    let d = &m.p.scenes[m.scenes[si].index()];
    let Some(SceneSetting::Map(e)) = d
        .settings
        .iter()
        .find(|s| matches!(s, SceneSetting::Map(_)))
    else {
        return Ok(None);
    };
    let refuse = |what: &str| LowerError::Unsupported {
        what: what.into(),
        at: m.at(&e.origin),
    };
    let Some((a, _)) = named(m, si) else {
        return Err(refuse("a scene's `map` of a computed map"));
    };
    let map = data(m, a).ok_or_else(|| refuse("a scene's `map` of no map"))?;
    if map.cell != 8 {
        return Err(refuse("a scene's `map` of 16-pixel cells"));
    }
    if map.storage.double {
        return Err(refuse("a scene's `map` of a `double` map"));
    }
    if let MapCells::Edits(_) = map.storage.cells {
        return Err(refuse("a scene's `map` of an `edits` map"));
    }
    let (w, h) = (map.rows.first().map_or(0, Vec::len), map.rows.len());
    let s = profile.screen;
    if !map.spawns.is_empty() && (w > usize::from(s.width_tiles) || h > usize::from(s.height_tiles))
    {
        // The interpreter stops here too (ldh-interp legend.rs).
        return Err(refuse(
            "a legend spawn in a map larger than the screen (the camera streamer's)",
        ));
    }
    if map.storage.cells == MapCells::Ram {
        let others =
            (0..m.scenes.len()).filter(|&o| o != si && named(m, o).is_some_and(|(x, _)| x == a));
        if others.count() > 0 {
            return Err(refuse(
                "a `ram` map several scenes show (its shadow lives with the `var`s)",
            ));
        }
    }
    Ok(Some(a))
}

/// The slot groups scene `si`'s legend spawns into, in reading order.
pub(crate) fn legend_keys(m: &Model<'_>, si: usize) -> Vec<(usize, Option<ast::PoolId>)> {
    named(m, si)
        .and_then(|(a, _)| data(m, a))
        .map(|d| {
            d.spawns
                .iter()
                .map(|s| (m.kind_ix(s.kind), s.pool))
                .collect()
        })
        .unwrap_or_default()
}

/// Each scene's `ram` map shadow's bytes, if it has one.
pub(crate) fn shadow_bytes(m: &Model<'_>) -> Vec<Option<u16>> {
    (0..m.scenes.len())
        .map(|si| {
            let d = data(m, named(m, si)?.0)?;
            (d.storage.cells == MapCells::Ram)
                .then(|| (d.rows.len() * d.rows.first().map_or(0, Vec::len)) as u16)
        })
        .collect()
}

/// The map each scene shows ([`shown`]).
pub(crate) fn shown_all(
    m: &Model<'_>,
    profile: &Profile,
) -> Result<Vec<Option<AssetId>>, LowerError> {
    (0..m.scenes.len())
        .map(|si| shown(m, si, profile))
        .collect()
}

/// Each scene's `map` setting as LIR ([`scene_map`]).
pub(crate) fn scene_maps(
    m: &Model<'_>,
    statics: &Statics,
    shown: &[Option<AssetId>],
    profile: &Profile,
) -> Result<Vec<Option<SceneMap>>, LowerError> {
    (0..m.scenes.len())
        .map(|si| {
            shown[si]
                .map(|a| scene_map(m, statics, si, a, profile))
                .transpose()
        })
        .collect()
}

/// The shown `ram` maps' shadows: each map with its address.
pub(crate) fn shadows(shown: &[Option<AssetId>], placed: &[Option<u16>]) -> Vec<(AssetId, u16)> {
    shown
        .iter()
        .zip(placed)
        .filter_map(|(a, s)| Some(((*a)?, (*s)?)))
        .collect()
}

/// Scene `si`'s `map` setting as LIR: its handle and legend spawns.
pub(crate) fn scene_map(
    m: &Model<'_>,
    statics: &Statics,
    si: usize,
    a: AssetId,
    profile: &Profile,
) -> Result<SceneMap, LowerError> {
    let map =
        data(m, a).ok_or_else(|| LowerError::Internal("a shown map that is not one".into()))?;
    let handle = crate::maps::handle(m.p, a)
        .ok_or_else(|| LowerError::Internal("a shown map with no handle".into()))?;
    let at = named(m, si).map_or_else(String::new, |(_, e)| m.at(&e.origin));
    let refuse = |what: String| LowerError::Unsupported {
        what,
        at: at.clone(),
    };
    let mut taken = vec![0u16; statics.groups.len()];
    let mut spawns = Vec::new();
    for s in &map.spawns {
        let kind = m.kind_ix(s.kind);
        let group = match s.pool {
            Some(p) => statics.pool_group(p),
            None => statics
                .single_group(kind)
                .ok_or_else(|| LowerError::Internal("a legend kind with no slot".into()))?,
        };
        let g = &statics.groups[group];
        if taken[group] == g.capacity {
            if s.pool.is_some_and(|p| m.p.pools[p.index()].recycle) {
                return Err(refuse(
                    "more legend spawns than a `recycle` pool holds".into(),
                ));
            }
            // A full pool makes none (ldh-interp legend.rs).
            continue;
        }
        taken[group] += 1;
        let decl = &m.p.kinds[s.kind.index()];
        if decl.fields.iter().any(|f| f.decl.name == "cell") {
            return Err(refuse(format!(
                "a legend spawn of `{}`, whose `cell` field the legend sets",
                decl.name
            )));
        }
        let pos = decl
            .fields
            .iter()
            .position(|f| f.root == Some(RootField::Pos))
            .ok_or_else(|| LowerError::Internal("a kind with no `pos`".into()))?;
        let [at_x, at_y] = statics.kind_vector(kind, ast::FieldIx(pos as u32))?;
        let cell = i64::from(map.cell);
        let px = |v: i64| Operand::Imm {
            value: v << 8,
            ty: Scalar::Px,
        };
        let mut args = vec![
            (at_x, px(i64::from(s.col) * cell)),
            (at_y, px(i64::from(s.row) * cell)),
        ];
        for arg in &s.args {
            let (offset, ty) = statics.kind_field(kind, arg.field)?;
            let fold = |e: &ast::Expr| {
                crate::fold::fold(m.p, e).ok_or_else(|| {
                    refuse("a legend spawn's argument that is not a constant".into())
                })
            };
            match (&arg.value.kind, ty) {
                (ExprKind::Vector { x, y }, None) => {
                    let at = statics.kind_vector(kind, arg.field)?;
                    for (at, v) in at.into_iter().zip([x.as_ref(), y.as_ref()]) {
                        let v = fold(v)?;
                        args.push((
                            at,
                            Operand::Imm {
                                value: v.raw(),
                                ty: v.ty(),
                            },
                        ));
                    }
                }
                (_, Some(_)) => {
                    let v = fold(&arg.value)?;
                    args.push((
                        offset,
                        Operand::Imm {
                            value: v.raw(),
                            ty: v.ty(),
                        },
                    ));
                }
                _ => return Err(refuse("this legend spawn argument".into())),
            }
        }
        spawns.push(LegendSpawn { group, args });
    }
    let hw = profile.maps;
    let at = hw
        .cell_address(0, 0, 0)
        .ok_or_else(|| LowerError::Internal("no hardware map".into()))?;
    let cols = map
        .rows
        .first()
        .map_or(0, Vec::len)
        .min(usize::from(hw.width_tiles));
    let rows = map.rows.len().min(usize::from(hw.height_tiles));
    Ok(SceneMap {
        map: handle as u8,
        at,
        stride: hw.width_tiles,
        cols: cols as u8,
        rows: rows as u8,
        spawns,
    })
}

/// Whether map `a` is `ram` and a scene shows it, so has a shadow.
pub(crate) fn ram_shown(m: &Model<'_>, a: AssetId) -> bool {
    data(m, a).is_some_and(|d| d.storage.cells == MapCells::Ram)
        && (0..m.scenes.len()).any(|si| named(m, si).is_some_and(|(x, _)| x == a))
}
