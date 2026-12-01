//! A scene's `map` setting (04 §7 ▸ Scene start; 05 ▸ Spawn points in
//! maps; patterns.md Errata 20, 36): the map it shows, named or chosen at
//! the scene's start from a top-level array of maps by a `var`
//! (`map LEVELS[level_no]`), the `ram` map's shadow on a page of its
//! scene's arm, or with the `var`s where several scenes name or choose the
//! map or a power-on start reads it, and the legend's spawns, each a slot taken as
//! a spawn statement takes one, live at once, its `pos` the cell's top
//! left pixel, a std.grid `cell: Cell` its column and row, and its
//! arguments constants; in a map larger than the screen each is a spawn
//! point, made as its cell enters the activation band (points.rs). The
//! interpreter's twin is ldh-interp assets.rs ▸ start_settings, legend.rs
//! and stream.rs.

use std::cell::Cell;

use ldh_ir::ast::{
    self, AssetData, AssetId, Builtin, Callee, ExprKind, MapCells, Name, RootField, SceneSetting,
    StmtKind,
};
use ldh_ir::lir::{LegendSpawn, Operand, SceneMap, ShownMap};
use ldh_tables::Scalar;
use ldh_target::Profile;

use crate::LowerError;
use crate::model::Model;
use crate::power_on::PowerOn;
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

/// A shadow's symbol, before its scene's index or, with the `var`s, its
/// map's name.
pub(crate) const SHADOW: &str = "wMapShadow_";

/// The maps scene `si`'s `map` setting can show, and the index that
/// chooses among them at the scene's start (ldh-ir spawns.rs ▸
/// `map_options`, which the slot groups' legend spawns read too).
pub(crate) fn options<'a>(
    m: &Model<'a>,
    si: usize,
) -> Option<(Vec<AssetId>, Option<&'a ast::Expr>)> {
    ldh_ir::spawns::map_options(m.p, &m.p.scenes[m.scenes[si].index()])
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
    }
    Ok(Some(Shown { maps, pick }))
}

/// Whether a field default's code can write a map: a scene's, whose run no
/// map is shown in, or a kind's, whose actor such a default may spawn
/// (ldh-gb maps.rs ▸ hide). One that emits runs handlers at once, so any
/// handler's write counts then. A power-on start calls no `proc`, so none.
pub(crate) fn default_writes(m: &Model<'_>) -> bool {
    let kinds = (m.p.kinds.iter()).flat_map(|k| k.fields.iter().map(|f| &f.decl));
    let scenes = m.p.scenes.iter().flat_map(|s| &s.fields);
    let once = |_: &ast::CallableDecl| false;
    let mut reach = ldh_ir::reach::Reach::new(m.p, &once);
    let (writes, emits) = (Cell::new(false), Cell::new(false));
    let mut see = |s: &ast::Stmt| match &s.kind {
        StmtKind::Call(c) => writes.set(
            writes.get()
                || matches!(
                    c.callee,
                    Callee::Builtin(Builtin::Settile | Builtin::Repaint | Builtin::ClearEdits)
                ),
        ),
        StmtKind::Emit { .. } => emits.set(true),
        _ => {}
    };
    for e in kinds.chain(scenes).filter_map(|f| f.default.as_ref()) {
        reach.walk_expr(e, &mut see);
    }
    if emits.get() {
        let handlers = (m.p.kinds.iter().flat_map(|k| &k.handlers))
            .chain(m.p.scenes.iter().flat_map(|s| &s.handlers));
        for h in handlers {
            reach.walk(&h.body.block, &mut see);
        }
    }
    writes.get()
}

/// A `ram` map's shadow's bytes, one a cell; None for any other map.
fn ram_bytes(m: &Model<'_>, a: AssetId) -> Option<u16> {
    let d = data(m, a).filter(|d| d.storage.cells == MapCells::Ram)?;
    // A map past 255 cells a side is refused (maps.rs ▸ `maps`).
    Some(u16::try_from(d.rows.len() * d.rows.first().map_or(0, Vec::len)).unwrap_or(u16::MAX))
}

/// The maps scene `si` chooses among at its start, if its `map` setting
/// chooses.
pub(crate) fn choices(m: &Model<'_>, si: usize) -> Option<Vec<AssetId>> {
    options(m, si).and_then(|(maps, pick)| pick.map(|_| maps))
}

/// Whether `ram` map `a`'s shadow is a place with the `var`s, outside
/// every scene's memory: some scene names it, and more than one names or
/// chooses it (06 ▸ Memory layout, review F14), each of whose starts loads
/// it; or one names it and a power-on start reads it (`power`), so
/// power-on loads it too, beside any other such, where scenes' arms would
/// overlap. A map only chosen has no shadow.
fn with_vars(m: &Model<'_>, power: &PowerOn, a: AssetId) -> bool {
    let named_by = |si: usize| named(m, si).is_some_and(|(x, _)| x == a);
    if !ram_shown(m, a) {
        return false;
    }
    let showing = (0..m.scenes.len())
        .filter(|&si| named_by(si) || choices(m, si).is_some_and(|c| c.contains(&a)))
        .take(2)
        .count();
    showing > 1 || power.maps.contains(&a)
}

/// Each scene's `ram` map shadow's bytes in its arm of the union, if it
/// has one: a `ram` map it alone names, none chooses and no power-on start
/// reads. A map only chosen is read from ROM: no `settile` reaches it
/// (maps.rs ▸ settile refuses a map no scene names, run_scenes.rs ▸
/// no_shadow_reach a handle that can be it), so its cells are always its
/// data, as the interpreter's shadow is.
pub(crate) fn shadow_bytes(m: &Model<'_>, power: &PowerOn) -> Vec<Option<u16>> {
    (0..m.scenes.len())
        .map(|si| {
            let (a, _) = named(m, si)?;
            ram_bytes(m, a).filter(|_| !with_vars(m, power, a))
        })
        .collect()
}

/// The `ram` maps' shadows that are program words, with the `var`s
/// ([`with_vars`]): each map, its word's name and its bytes.
pub(crate) fn var_shadows(m: &Model<'_>, power: &PowerOn) -> Vec<(AssetId, String, u16)> {
    (0..m.p.assets.len() as u32)
        .map(AssetId)
        .filter(|&a| with_vars(m, power, a))
        .filter_map(|a| {
            let name = format!("{SHADOW}{}", m.p.assets[a.index()].name);
            Some((a, name, ram_bytes(m, a)?))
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

/// The shown `ram` maps' shadows, each named map with its address: a
/// scene's own where the union placed it (`placed`), one with the `var`s
/// where [`Statics`] did.
pub(crate) fn shadows(
    m: &Model<'_>,
    statics: &Statics,
    shown: &[Option<Shown<'_>>],
    placed: &[Option<u16>],
) -> Result<Vec<(AssetId, u16)>, LowerError> {
    let mut out: Vec<(AssetId, u16)> = shown
        .iter()
        .zip(placed)
        .filter_map(|(s, p)| {
            let s = s.as_ref()?;
            match (s.maps.as_slice(), s.pick) {
                ([a], None) => Some((*a, (*p)?)),
                _ => None,
            }
        })
        .collect();
    for (a, name, _) in var_shadows(m, &statics.power_on) {
        let word = statics
            .words
            .iter()
            .find(|w| w.name == name)
            .ok_or_else(|| LowerError::Internal(format!("no word {name}")))?;
        out.push((a, word.address));
    }
    Ok(out)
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
