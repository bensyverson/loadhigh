//! Maps as logic reads them (05 ▸ std.platformer ▸ The one map read;
//! patterns.md Errata 20): each map asset's cells and its tileset's flag
//! bytes as LIR data, a map value as its handle (its index among the
//! program's maps, a `u8`), and `props_at` and `tile_at` as ops. A
//! `props_at` value is a `TileProps` record, one `bool` leaf per tile
//! property, each taken from the flag byte the op computes.

use ldh_ir::ast::{self, Arg, AssetData, AssetId, Builtin, Callee, Origin};
use ldh_ir::lir::{self, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

fn unsupported(what: String) -> LowerError {
    LowerError::Unsupported {
        what,
        at: String::new(),
    }
}

/// The handle of map asset `a`: its index among the program's maps, the
/// byte a saved map handle's record holds too (ldh-ir's `sav::map_handle`).
pub(crate) fn handle(p: &ast::Program, a: AssetId) -> Option<usize> {
    ldh_ir::sav::map_handle(p, a)
}

/// Every map asset of `p`, in declaration order, as LIR data, with the
/// `shadows` of the `ram` maps scenes show and the `logs` of the `edits`
/// maps; and the tiles the maps'
/// tilesets take past the font's `glyphs` (each tileset's kinds in order,
/// from the first tile past the glyphs; tile 0 stays blank), as a count
/// and, for each tileset whose art the host gave in `art`, the run the
/// ROM loads.
pub(crate) fn maps(
    p: &ast::Program,
    shadows: &[(AssetId, u16)],
    logs: &[(AssetId, lir::EditLog)],
    glyphs: usize,
    art: &[lir::TilesetArt],
) -> Result<(Vec<lir::Map>, usize, Vec<lir::TileRun>), LowerError> {
    // Each tileset's first tile and its maps' cell size: a `cell 16`
    // map's kind takes four tiles (patterns.md Errata 36).
    let mut tilesets: Vec<(AssetId, usize, u8)> = Vec::new();
    let mut tiles = 0;
    if p.tile_props.len() > 8 {
        return Err(unsupported(format!(
            "{} tile properties (the flag byte `props_at` reads holds 8)",
            p.tile_props.len()
        )));
    }
    let solid = p
        .tile_props
        .iter()
        .position(|n| n == "solid")
        .map_or(0, |i| 1u8 << i);
    let mut out = Vec::new();
    let mut runs = Vec::new();
    for (ai, d) in p.assets.iter().enumerate() {
        let AssetData::Map(m) = &d.data else {
            continue;
        };
        let (height, width) = (m.rows.len(), m.rows.first().map_or(0, Vec::len));
        if width > 255 || height > 255 {
            return Err(unsupported(format!(
                "map `{}` of {width}x{height} cells (a cell index past a byte)",
                d.name
            )));
        }
        let kinds = p
            .assets
            .get(m.tileset.index())
            .map_or(0, |t| t.members.len());
        let per_kind = usize::from((m.cell / 8).max(1)).pow(2);
        let base = match tilesets.iter().find(|(t, _, _)| *t == m.tileset) {
            Some(&(_, _, c)) if c != m.cell => {
                return Err(unsupported(format!(
                    "map `{}`'s tileset drawn by maps of two cell sizes",
                    d.name
                )));
            }
            Some(&(_, b, _)) => b,
            None => {
                let mut b = usize::from(lir::FIRST_GLYPH) + glyphs + tiles;
                // A `cell 16` tileset a tile animation animates starts at
                // a multiple of 4 tiles, so each base's 64 bytes lie
                // within one page and a step is one queue entry
                // (ldh-interp animtiles.rs).
                if per_kind == 4 && animated(p, m.tileset) {
                    let pad = b.next_multiple_of(4) - b;
                    b += pad;
                    tiles += pad;
                }
                tilesets.push((m.tileset, b, m.cell));
                tiles += kinds * per_kind;
                b
            }
        };
        let first_tile = u8::try_from(base)
            .ok()
            .filter(|&b| usize::from(b) + kinds * per_kind <= 256)
            .ok_or_else(|| {
                unsupported(format!(
                    "map `{}`'s tiles past the 256 one background map indexes",
                    d.name
                ))
            })?;
        if !runs.iter().any(|r: &lir::TileRun| r.first == first_tile)
            && let Some(run) = tile_run(p, m.tileset, first_tile, kinds * per_kind, art)
        {
            runs.push(run);
        }
        let shadow = shadows
            .iter()
            .find(|(a, _)| a.index() == ai)
            .map(|&(_, s)| s);
        let edits = logs.iter().find(|(a, _)| a.index() == ai).map(|&(_, l)| l);
        let mut props = vec![0u8; kinds];
        if let Some(AssetData::Tiles { props: set }) =
            p.assets.get(m.tileset.index()).map(|t| &t.data)
        {
            for tp in set {
                for &k in &tp.kinds {
                    if let Some(f) = props.get_mut(usize::from(k)) {
                        *f |= 1 << tp.prop.index();
                    }
                }
            }
        }
        let mut cells = Vec::with_capacity(width * height);
        for row in &m.rows {
            for c in row {
                let k = c.ok_or_else(|| {
                    unsupported(format!("map `{}`: a cell with no tile kind", d.name))
                })?;
                cells.push(
                    u8::try_from(k).map_err(|_| {
                        unsupported(format!("map `{}`: a tile kind past 255", d.name))
                    })?,
                );
            }
        }
        out.push(lir::Map {
            name: d.name.clone(),
            width: width as u8,
            height: height as u8,
            cells,
            props,
            off_column: solid,
            shadow,
            first_tile,
            edits,
            tiles: (m.cell / 8).max(1),
            bank: m.bank.clone(),
        });
    }
    if out.len() > 128 {
        return Err(unsupported("more than 128 maps".into()));
    }
    Ok((out, tiles, runs))
}

/// Whether some `animtiles` animates tileset `tileset`.
fn animated(p: &ast::Program, tileset: AssetId) -> bool {
    p.assets
        .iter()
        .any(|a| matches!(&a.data, AssetData::AnimTiles(t) if t.tileset == tileset))
}

/// Tileset `tileset`'s run of `count` tiles loaded at `first`, from its
/// art in `art`: a tile the art lacks blank, as the interpreter draws one
/// the strip does not hold. None when the host gave no art for it.
fn tile_run(
    p: &ast::Program,
    tileset: AssetId,
    first: u8,
    count: usize,
    art: &[lir::TilesetArt],
) -> Option<lir::TileRun> {
    let name = &p.assets.get(tileset.index())?.name;
    let found = art.iter().find(|a| a.name == *name)?;
    let mut tiles = found.tiles.clone();
    tiles.resize(count * 16, 0);
    Some(lir::TileRun {
        tileset: name.clone(),
        first,
        tiles,
    })
}

impl Lower<'_> {
    /// The map a scene shows as a value: `Level.map` (`scene`), or `map`,
    /// the running scene's (None: every scene the code can run in). A
    /// map every such scene names is its handle; one chosen at a scene's
    /// start is `wMapShown`, which the scene's start stores (patterns.md
    /// Errata 36).
    pub(crate) fn scene_map_value(
        &self,
        scene: Option<usize>,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        let scenes = match (scene, &self.run_scenes) {
            (Some(s), _) => vec![s],
            (None, Some(v)) => v.clone(),
            // A routine lowered only to find its callees keeps nothing.
            (None, None) => {
                return Ok(Operand::Imm {
                    value: 0,
                    ty: Scalar::U8,
                });
            }
        };
        let named: Vec<Option<AssetId>> = scenes
            .iter()
            .map(|&s| crate::scene_maps::named(self.m, s).map(|(a, _)| a))
            .collect();
        if let Some(Some(a)) = named.first()
            && named.iter().all(|n| *n == Some(*a))
        {
            let h = handle(self.m.p, *a)
                .ok_or_else(|| LowerError::Internal("a shown map with no handle".into()))?;
            return Ok(Operand::Imm {
                value: h as i64,
                ty: Scalar::U8,
            });
        }
        match self
            .statics
            .words
            .iter()
            .find(|w| w.name == crate::statics::MAP_SHOWN)
        {
            Some(w) if named.iter().all(Option::is_none) => Ok(Operand::Abs {
                address: w.address,
                ty: Scalar::U8,
            }),
            _ => Err(self.unsupported(
                "the scene's map read from code that scenes showing other maps run",
                o,
            )),
        }
    }

    /// A `props_at`, `tile_at` or `settile` call's (`what`'s) first three
    /// operands: the map handle and the cell's column and row as `i16`s;
    /// refused by name where the handle can name a `ram` map a scene the
    /// code runs in does not show (run_scenes.rs ▸ ram_map_reach).
    fn cell_args(
        &mut self,
        args: &[Arg],
        what: &str,
        o: &Origin,
    ) -> Result<[Operand; 3], LowerError> {
        let [Arg::Value(m), Arg::Value(cx), Arg::Value(cy)] = args else {
            return Err(LowerError::Internal("a map read of other arguments".into()));
        };
        self.ram_map_reach(m, what, o)?;
        let map = self.expr(m)?;
        let mut xy = Vec::new();
        for v in [cx, cy] {
            let src = self.expr(v)?;
            if src.ty() == Scalar::I16 {
                xy.push(src);
                continue;
            }
            if !src.ty().integer() {
                return Err(self.unsupported("a map cell of a fractional column or row", o));
            }
            let t = self.temp(&ast::Type::Scalar(Scalar::I16), o)?;
            self.op(
                o,
                Op::Cast {
                    dst: t.clone(),
                    src,
                },
            );
            xy.push(t);
        }
        let cy = xy.pop().expect("two");
        let cx = xy.pop().expect("two");
        Ok([map, cx, cy])
    }

    /// `props_at(m, cx, cy)`'s leaves: the flag byte into a temporary,
    /// then each property's `bool` from its bit.
    pub(crate) fn props_parts(
        &mut self,
        c: &ast::Call,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let [map, cx, cy] = self.cell_args(&c.args, "props_at", o)?;
        let flags = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
        self.op(
            o,
            Op::PropsAt {
                dst: flags.clone(),
                map,
                cx,
                cy,
            },
        );
        let mut out = Vec::new();
        for i in 0..self.m.p.tile_props.len() {
            let leaf = self.temp(&ast::Type::Scalar(Scalar::Bool), o)?;
            self.bit_of(o, &flags, i, &leaf);
            out.push(leaf);
        }
        Ok(out)
    }

    /// `props_at(m, cx, cy).f`: the flag byte, then the one property's
    /// `bool` in the same temporary.
    pub(crate) fn props_field(
        &mut self,
        c: &ast::Call,
        f: ast::FieldIx,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        let [map, cx, cy] = self.cell_args(&c.args, "props_at", o)?;
        let flags = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
        self.op(
            o,
            Op::PropsAt {
                dst: flags.clone(),
                map,
                cx,
                cy,
            },
        );
        let Operand::Tmp { index, .. } = flags else {
            return Err(LowerError::Internal("a temporary that is not one".into()));
        };
        let leaf = Operand::Tmp {
            index,
            ty: Scalar::Bool,
        };
        self.bit_of(o, &flags, f.index(), &leaf);
        Ok(leaf)
    }

    /// `leaf` = whether bit `i` of `flags` is set; `leaf` may be `flags`'
    /// own byte.
    fn bit_of(&mut self, o: &Origin, flags: &Operand, i: usize, leaf: &Operand) {
        let Operand::Tmp { index, .. } = *leaf else {
            return;
        };
        let byte = Operand::Tmp {
            index,
            ty: Scalar::U8,
        };
        self.op(
            o,
            Op::Bin {
                op: lir::Arith::And,
                dst: byte.clone(),
                a: flags.clone(),
                b: Operand::Imm {
                    value: 1 << i,
                    ty: Scalar::U8,
                },
            },
        );
        self.op(
            o,
            Op::Set {
                dst: leaf.clone(),
                cond: lir::Cond::Truthy(byte),
            },
        );
    }

    /// `settile(m, cx, cy, t)` of a `ram` map a scene shows or an `edits`
    /// map, named, or a handle the emitter looks the map's storage up
    /// through (ldh-gb maps.asm ▸ MapSetTileAny, which stops at a map with
    /// neither, as the interpreter stops a `settile` on one).
    pub(crate) fn settile(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Value(_), _, _, Arg::Value(t)] = c.args.as_slice() else {
            return Err(LowerError::Internal(
                "a `settile` of other arguments".into(),
            ));
        };
        self.set_tile(o, &c.args[..3], Some(t))
    }

    /// `repaint(m, cx, cy)`: `settile(m, cx, cy, tile_at(m, cx, cy))`, the
    /// cell read into a temporary and set from it, so the same routines
    /// run and the same forms are refused as for a `settile` of `m`.
    pub(crate) fn repaint(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Value(_), _, _] = c.args.as_slice() else {
            return Err(LowerError::Internal(
                "a `repaint` of other arguments".into(),
            ));
        };
        self.set_tile(o, &c.args, None)
    }

    /// A `settile` of the cell `args` (the map, the column, the row) names
    /// to `tile`, or, for None, a `repaint`: to the tile the cell holds.
    fn set_tile(
        &mut self,
        o: &Origin,
        args: &[Arg],
        tile: Option<&ast::Expr>,
    ) -> Result<(), LowerError> {
        let what = if tile.is_some() { "settile" } else { "repaint" };
        let Arg::Value(m) = &args[0] else {
            return Err(LowerError::Internal("a map cell of other arguments".into()));
        };
        let shown = match m.kind {
            ast::ExprKind::Name(ast::Name::Asset(a)) => {
                crate::scene_maps::ram_shown(self.m, a) || crate::edit_logs::is_edits(self.m, a)
            }
            _ => self.any_handle_stores(),
        };
        if !shown {
            return Err(self.unsupported(
                "a `settile` on a map not named beside a `ram` map, or on a map with no `edits` log and no scene's `ram` map (its shadow)",
                o,
            ));
        }
        if !matches!(m.kind, ast::ExprKind::Name(ast::Name::Asset(_))) {
            self.no_shadow_reach(m, what, o)?;
        }
        self.settile_in_hardware(m, &args[1..3], o)?;
        let allow_tear = self.allow_tear(&format!("`{what}`"), o)?;
        let [map, cx, cy] = self.cell_args(&args[..3], what, o)?;
        let tile = match tile {
            Some(t) => self.expr(t)?,
            None => {
                let kind = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
                self.op(
                    o,
                    Op::TileAt {
                        dst: kind.clone(),
                        map: map.clone(),
                        cx: cx.clone(),
                        cy: cy.clone(),
                    },
                );
                kind
            }
        };
        self.op(
            o,
            Op::SetTile {
                map,
                cx,
                cy,
                tile,
                allow_tear,
            },
        );
        Ok(())
    }

    /// Whether a `settile` of a map handle not named can go through the
    /// ROM's routine for handles (ldh-gb map_settile.rs ▸ settile): a map has an
    /// `edits` log, or a scene shows a `ram` map, whose shadow it writes.
    fn any_handle_stores(&self) -> bool {
        self.any_edits_map()
            || (0..self.m.p.assets.len() as u32)
                .any(|a| crate::scene_maps::ram_shown(self.m, AssetId(a)))
    }

    /// Whether the program has an `edits` map, so a `clear_edits` of a map
    /// handle not named can go through ldh-gb maps.asm ▸ MapClearEdits,
    /// which stops at a map with no log, as the interpreter does.
    fn any_edits_map(&self) -> bool {
        self.m.p.assets.iter().any(|d| {
            matches!(&d.data, AssetData::Map(m) if matches!(m.storage.cells, ast::MapCells::Edits(_)))
        })
    }

    /// `clear_edits(m)` (question 730 (b)) of an `edits` map, named or any
    /// handle where [`Self::any_edits_map`]; one naming a map with no
    /// log, which the interpreter stops, is refused.
    pub(crate) fn clear_edits(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Value(m)] = c.args.as_slice() else {
            return Err(LowerError::Internal(
                "a `clear_edits` of other arguments".into(),
            ));
        };
        let logs = match m.kind {
            ast::ExprKind::Name(ast::Name::Asset(a)) => crate::edit_logs::is_edits(self.m, a),
            _ => self.any_edits_map(),
        };
        if !logs {
            return Err(self.unsupported("a `clear_edits` on a map with no `edits N` log", o));
        }
        let allow_tear = self.allow_tear("`clear_edits`", o)?;
        let map = self.expr(m)?;
        self.op(o, Op::ClearEdits { map, allow_tear });
        Ok(())
    }

    /// Refuses a `settile` at a constant cell of the map past the hardware
    /// map's columns or rows where the camera streamer does not hold the
    /// map as a ring, which the interpreter stops (ldh-interp assets.rs ▸
    /// queue_cell); one known only at run time stops the ROM there (ldh-gb
    /// maps.asm ▸ MapSetTile). An `edits` or `ram` map's cell past it is
    /// logged or written to the shadow, and drawn while the ring holds it
    /// (ldh-gb maps.asm ▸ MapEditQueue, MapSetTileRing).
    fn settile_in_hardware(&self, m: &ast::Expr, xy: &[Arg], o: &Origin) -> Result<(), LowerError> {
        let ast::ExprKind::Name(ast::Name::Asset(a)) = m.kind else {
            return Ok(());
        };
        if crate::edit_logs::is_edits(self.m, a) {
            return Ok(());
        }
        let Some(AssetData::Map(d)) = self.m.p.assets.get(a.index()).map(|d| &d.data) else {
            return Ok(());
        };
        // A streamed `ram` map's cell past the hardware map is its
        // shadow's, drawn while the ring holds it (ldh-gb maps.asm ▸
        // MapSetTileRing).
        if crate::stream::ringed(self.m.profile(), d) == Ok(true) {
            return Ok(());
        }
        let hw = self.m.profile().maps;
        // A `cell 16` map's cell is two hardware tiles a side.
        let side = u16::from(d.cell / 8).max(1);
        let bounds = [
            (d.rows.first().map_or(0, Vec::len), hw.width_tiles / side),
            (d.rows.len(), hw.height_tiles / side),
        ];
        for (arg, (cells, hw)) in xy.iter().zip(bounds) {
            let Arg::Value(e) = arg else { continue };
            let Some(v) = crate::fold::fold(self.m.p, e).map(|v| v.raw()) else {
                continue;
            };
            if v >= i64::from(hw) && usize::try_from(v).is_ok_and(|v| v < cells) {
                return Err(self.unsupported(
                    "a `settile` past the hardware's tile map (the camera streamer's ring)",
                    o,
                ));
            }
        }
        Ok(())
    }

    /// `tile_at(m, cx, cy)` into `dst`.
    pub(crate) fn tile_at_into(
        &mut self,
        c: &ast::Call,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let [map, cx, cy] = self.cell_args(&c.args, "tile_at", o)?;
        self.op(o, Op::TileAt { dst, map, cx, cy });
        Ok(())
    }
}

/// Whether `c` is a call of built-in `b`.
pub(crate) fn is_builtin(c: &ast::Call, b: Builtin) -> bool {
    c.callee == Callee::Builtin(b)
}
