//! A scene's `map` setting (04 §7 ▸ Scene start; 05 ▸ Spawn points in
//! maps; patterns.md Errata 20, 36): the map it shows, named or chosen at
//! the scene's start from a top-level array of maps by a `var`
//! (`map LEVELS[level_no]`), the `ram` map's shadow on a page of its
//! scene's arm, and the legend's spawns, each a slot taken as a spawn
//! statement takes one, live at once, its `pos` the cell's top left pixel,
//! a std.grid `cell: Cell` its column and row, and its arguments
//! constants; in a map larger than the screen each is a spawn point,
//! made as its cell enters the activation band (points.rs). The
//! interpreter's twin is ldh-interp assets.rs ▸ start_settings, legend.rs
//! and stream.rs.

use ldh_ir::ast::{
    self, AssetData, AssetId, ExprKind, MapCells, Mutability, Name, RootField, SceneSetting,
};
use ldh_ir::lir::{LegendSpawn, Operand, SceneMap, ShownMap};
use ldh_tables::Scalar;
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// The map asset scene `si` (walk order) shows, if its `map` setting
/// names one by name; [`shown`] refuses any other value but a choice
/// from a top-level array ([`options`]).
pub(crate) fn named<'a>(m: &Model<'a>, si: usize) -> Option<(AssetId, &'a ast::Expr)> {
    match setting(m, si)?.kind {
        ExprKind::Name(Name::Asset(a)) => Some((a, setting(m, si)?)),
        _ => None,
    }
}

/// Scene `si`'s `map` setting's value.
fn setting<'a>(m: &Model<'a>, si: usize) -> Option<&'a ast::Expr> {
    let d = &m.p.scenes[m.scenes[si].index()];
    d.settings.iter().find_map(|s| match s {
        SceneSetting::Map(e) => Some(e),
        _ => None,
    })
}

/// The maps scene `si`'s `map` setting can show, and the index that
/// chooses among them at the scene's start: one named map and no index,
/// or the elements of a top-level `let` array of named maps and the
/// index into it. None for a scene with no `map`, or a value of another
/// form.
pub(crate) fn options<'a>(
    m: &Model<'a>,
    si: usize,
) -> Option<(Vec<AssetId>, Option<&'a ast::Expr>)> {
    let e = setting(m, si)?;
    match &e.kind {
        ExprKind::Name(Name::Asset(a)) => Some((vec![*a], None)),
        ExprKind::Index { base, index } => {
            let ExprKind::Name(Name::Global(g)) = base.kind else {
                return None;
            };
            let d = &m.p.globals[g.index()];
            if d.mutability != Mutability::Let {
                return None;
            }
            let ExprKind::Array(items) = &d.value.as_ref()?.kind else {
                return None;
            };
            let maps = items
                .iter()
                .map(|i| match i.kind {
                    ExprKind::Name(Name::Asset(a)) => Some(a),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some((maps, Some(index.as_ref())))
        }
        _ => None,
    }
}

fn data<'a>(m: &Model<'a>, a: AssetId) -> Option<&'a ast::MapData> {
    match &m.p.assets.get(a.index())?.data {
        AssetData::Map(d) => Some(d),
        _ => None,
    }
}

/// What scene `si` shows: the maps it can, and the index choosing one.
#[derive(Clone)]
pub(crate) struct Shown<'a> {
    pub maps: Vec<AssetId>,
    pub pick: Option<&'a ast::Expr>,
}

/// The maps scene `si` can show, refusing what the backend does not build.
pub(crate) fn shown<'a>(
    m: &Model<'a>,
    si: usize,
    profile: &Profile,
) -> Result<Option<Shown<'a>>, LowerError> {
    let Some(e) = setting(m, si) else {
        return Ok(None);
    };
    let refuse = |what: &str| LowerError::Unsupported {
        what: what.into(),
        at: m.at(&e.origin),
    };
    let Some((maps, pick)) = options(m, si) else {
        return Err(refuse(
            "a scene's `map` of a computed map other than a top-level array's element",
        ));
    };
    if maps.len() > 256 {
        return Err(refuse("a scene's `map` of more than 256 maps"));
    }
    for &a in &maps {
        let map = data(m, a).ok_or_else(|| refuse("a scene's `map` of no map"))?;
        if map.cell != 8 && map.cell != 16 {
            return Err(refuse("a scene's `map` of cells neither 8 nor 16 pixels"));
        }
        if map.storage.double {
            return Err(refuse("a scene's `map` of a `double` map"));
        }
        if let Some(what) = crate::points::refused(profile, map) {
            return Err(refuse(&what));
        }
        if pick.is_some() && map.storage.cells == MapCells::Ram && ram_shown(m, a) {
            // Its shadow is the naming scene's memory, which its row table
            // points at (Errata 36: a chosen map is read from ROM).
            return Err(refuse(
                "a scene's `map` choosing a `ram` map another scene names (its shadow)",
            ));
        }
    }
    if pick.is_none()
        && let Some(&a) = maps.first()
        && data(m, a).is_some_and(|d| d.storage.cells == MapCells::Ram)
    {
        let others =
            (0..m.scenes.len()).filter(|&o| o != si && named(m, o).is_some_and(|(x, _)| x == a));
        if others.count() > 0 {
            return Err(refuse(
                "a `ram` map several scenes show (its shadow lives with the `var`s)",
            ));
        }
        if (0..m.scenes.len())
            .any(|o| options(m, o).is_some_and(|(maps, pick)| pick.is_some() && maps.contains(&a)))
        {
            return Err(refuse(
                "a `ram` map one scene names and another chooses (its shadow)",
            ));
        }
    }
    Ok(Some(Shown { maps, pick }))
}

/// The slot groups scene `si`'s legends spawn into, in reading order, each
/// map it can show in turn.
pub(crate) fn legend_keys(m: &Model<'_>, si: usize) -> Vec<(usize, Option<ast::PoolId>)> {
    options(m, si)
        .map(|(maps, _)| maps)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| data(m, a))
        .flat_map(|d| d.spawns.iter().map(|s| (m.kind_ix(s.kind), s.pool)))
        .collect()
}

/// Each scene's `ram` map shadow's bytes, if it has one: a named `ram`
/// map's. A map chosen at the scene's start is read from ROM: no
/// `settile` reaches it (maps.rs ▸ settile refuses a map no scene names),
/// so its cells are always its data, as the interpreter's shadow is.
pub(crate) fn shadow_bytes(m: &Model<'_>) -> Vec<Option<u16>> {
    (0..m.scenes.len())
        .map(|si| {
            let d = data(m, named(m, si)?.0)?;
            (d.storage.cells == MapCells::Ram)
                .then(|| (d.rows.len() * d.rows.first().map_or(0, Vec::len)) as u16)
        })
        .collect()
}

/// The maps each scene shows ([`shown`]).
pub(crate) fn shown_all<'a>(
    m: &Model<'a>,
    profile: &Profile,
) -> Result<Vec<Option<Shown<'a>>>, LowerError> {
    (0..m.scenes.len())
        .map(|si| shown(m, si, profile))
        .collect()
}

/// Whether some scene's map is chosen at its start, so the chosen
/// handle is kept in `wMapShown`.
pub(crate) fn any_chosen(m: &Model<'_>) -> bool {
    (0..m.scenes.len()).any(|si| options(m, si).is_some_and(|(_, pick)| pick.is_some()))
}

/// Each scene's `map` setting as LIR ([`scene_map`] per map it can show),
/// its index read at the scene's start from `pick` (a `var`, or a
/// constant).
pub(crate) fn scene_maps(
    m: &Model<'_>,
    statics: &Statics,
    shown: &[Option<Shown<'_>>],
    profile: &Profile,
) -> Result<Vec<Option<ShownMap>>, LowerError> {
    (0..m.scenes.len())
        .map(|si| {
            let Some(s) = &shown[si] else {
                return Ok(None);
            };
            let pick = s.pick.map(|e| pick_operand(m, statics, e)).transpose()?;
            let options = s
                .maps
                .iter()
                .map(|&a| scene_map(m, statics, si, a, profile))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(ShownMap { pick, options }))
        })
        .collect()
}

/// The index of a chosen scene map as an operand the scene's start can
/// read: a `var`'s place, or a constant.
fn pick_operand(m: &Model<'_>, statics: &Statics, e: &ast::Expr) -> Result<Operand, LowerError> {
    let refuse = || LowerError::Unsupported {
        what: "a scene's `map` chosen by an index other than a `var` or a constant".into(),
        at: m.at(&e.origin),
    };
    if let Some(v) = crate::fold::fold(m.p, e) {
        return Ok(Operand::Imm {
            value: v.raw(),
            ty: v.ty(),
        });
    }
    let ExprKind::Name(Name::Global(g)) = e.kind else {
        return Err(refuse());
    };
    let slot = statics.vars.get(&g.0).ok_or_else(refuse)?;
    match slot.scalar() {
        Some(ty) if ty.bytes() == 1 && ty.integer() => Ok(Operand::Abs {
            address: slot.offset,
            ty,
        }),
        _ => Err(refuse()),
    }
}

/// The shown `ram` maps' shadows: each named map with its address.
pub(crate) fn shadows(shown: &[Option<Shown<'_>>], placed: &[Option<u16>]) -> Vec<(AssetId, u16)> {
    shown
        .iter()
        .zip(placed)
        .filter_map(|(s, p)| {
            let s = s.as_ref()?;
            match (s.maps.as_slice(), s.pick) {
                ([a], None) => Some((*a, (*p)?)),
                _ => None,
            }
        })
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
    let at = setting(m, si).map_or_else(String::new, |e| m.at(&e.origin));
    let refuse = |what: String| LowerError::Unsupported {
        what,
        at: at.clone(),
    };
    // A map larger than the screen's spawns are points, each made as its
    // cell enters the band (points.rs), so every one is kept, a full pool
    // being met then.
    let points = crate::points::has_points(profile, map);
    let mut taken = vec![0u16; statics.groups.len()];
    let mut spawns = Vec::new();
    let mut spawned = Vec::new();
    for s in &map.spawns {
        let kind = m.kind_ix(s.kind);
        let group = match s.pool {
            Some(p) => statics
                .pool_group(p)
                .ok_or_else(|| LowerError::Internal("a legend pool with no group".into()))?,
            None => statics
                .single_group(kind)
                .ok_or_else(|| LowerError::Internal("a legend kind with no slot".into()))?,
        };
        let g = &statics.groups[group];
        let recycle = s.pool.is_some_and(|p| m.p.pools[p.index()].recycle);
        if !points && taken[group] == g.capacity {
            if recycle {
                return Err(refuse(
                    "more legend spawns than a `recycle` pool holds".into(),
                ));
            }
            // A full pool makes none (ldh-interp legend.rs).
            continue;
        }
        taken[group] += 1;
        let decl = &m.p.kinds[s.kind.index()];
        let pos = decl
            .fields
            .iter()
            .position(|f| f.root == Some(RootField::Pos))
            .ok_or_else(|| LowerError::Internal("a kind with no `pos`".into()))?;
        let [at_x, at_y] = statics.kind_vector(kind, ast::FieldIx(pos as u32))?;
        spawned.push(crate::points::Spawned {
            group,
            recycle,
            size: (decl.size.width, decl.size.height),
            pos: [at_x, at_y],
        });
        let cell = i64::from(map.cell);
        let px = |v: i64| Operand::Imm {
            value: v << 8,
            ty: Scalar::Px,
        };
        let mut args = vec![
            (at_x, px(i64::from(s.col) * cell)),
            (at_y, px(i64::from(s.row) * cell)),
        ];
        // std.grid's `cell: Cell`, the cell's column and row; the entry's
        // arguments, stored after, override it (ldh-interp legend.rs ▸
        // legend_cell).
        if let Some(f) = decl.fields.iter().position(|f| f.decl.name == "cell")
            && let ast::Type::Record(r) = decl.fields[f].decl.ty
            && m.p.records[r.index()].name == "grid.Cell"
        {
            let slot = statics.kind_slot(kind, ast::FieldIx(f as u32))?;
            let [x, y] = slot.leaves.as_slice() else {
                return Err(refuse(
                    "a legend `cell` of other leaves than x and y".into(),
                ));
            };
            for (leaf, v) in [(x, s.col), (y, s.row)] {
                if leaf.ty != Scalar::I8 || v > 127 {
                    return Err(refuse("a legend cell past `Cell`'s range".into()));
                }
                args.push((
                    slot.offset + leaf.rel,
                    Operand::Imm {
                        value: i64::from(v),
                        ty: Scalar::I8,
                    },
                ));
            }
        }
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
                (kind, None) => {
                    let what = crate::naming::expr_kind(kind);
                    return Err(refuse(format!(
                        "{what} as a legend spawn's argument for a record field"
                    )));
                }
            }
        }
        spawns.push(LegendSpawn { group, args });
    }
    let points = points
        .then(|| crate::points::table(profile, statics, map, &spawned))
        .transpose()
        .map_err(refuse)?;
    let hw = profile.maps;
    let at = hw
        .cell_address(0, 0, 0)
        .ok_or_else(|| LowerError::Internal("no hardware map".into()))?;
    let tiles = (map.cell / 8).max(1);
    let cols = map
        .rows
        .first()
        .map_or(0, Vec::len)
        .min(usize::from(hw.width_tiles / u16::from(tiles)));
    let rows = map
        .rows
        .len()
        .min(usize::from(hw.height_tiles / u16::from(tiles)));
    Ok(SceneMap {
        map: handle as u8,
        at,
        stride: hw.width_tiles,
        cols: cols as u8,
        rows: rows as u8,
        spawns,
        tiles,
        points,
    })
}

/// Whether map `a` is `ram` and a scene shows it, so has a shadow.
pub(crate) fn ram_shown(m: &Model<'_>, a: AssetId) -> bool {
    data(m, a).is_some_and(|d| d.storage.cells == MapCells::Ram)
        && (0..m.scenes.len()).any(|si| named(m, si).is_some_and(|(x, _)| x == a))
}
