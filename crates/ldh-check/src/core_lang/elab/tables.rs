//! Tables and raster bands into the typed AST (design part 12 ▸
//! Positions): each cell `Exactly` its column's field type, and each band
//! value `Exactly` its target's type (04 §7 ▸ Raster bands: a `u8` for
//! `scroll.x` and `scroll.y`, a `bool` for `show`), elaborated in the band
//! region, where `line` is the scanline, a `u8` (rulings ▸ Sixty-second
//! round 2). The checks no judge owns (D-TABLE-PAYLOAD-UNION,
//! D-RASTER-TARGET, a band's names, D-RASTER-TARGET-TWICE) stay today's
//! checker's.

use ldh_ir::ast::{
    Band as IrBand, FieldIx, Origin, Program, RasterDecl, RasterTarget, TableId, TableRow, Type,
};

use super::super::stmt::{Band, Row};
use super::super::tree::Ident;
use super::work::Upstream;
use super::{Elab, Region, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    /// A part the elaborator cannot build that no diagnostic explains: a
    /// defect where today's checker accepted the program, else what it
    /// reported.
    pub(super) fn gap(&mut self, origin: Origin, what: String) -> Reported {
        if self.old_clean {
            self.defect(origin, what)
        } else {
            Reported::upstream(Upstream::Checker)
        }
    }

    /// Table `name`: its columns, each a field of its row record, and its
    /// rows, each cell `Exactly` its column's type.
    pub(super) fn table(
        &mut self,
        origin: Origin,
        name: &str,
        columns: &[Ident<'a>],
        rows: &[Row<'a>],
        prog: &mut Program,
    ) -> Result<(), Reported> {
        self.label = format!("table {name}");
        let Some(id) = self.decls.tables.id(name) else {
            return Ok(());
        };
        let Some(record) = self.decls.row_record(TableId(id)) else {
            if let Some(why) = self.table_of_no_record(origin, name, columns) {
                return Err(why);
            }
            return Err(self.gap(origin, format!("a table with no row record: {name}")));
        };
        let fields = self
            .decls
            .syms
            .records
            .get(self.decls.records.name(record.0))
            .cloned()
            .unwrap_or_default();
        let mut ixs = Vec::new();
        let mut types = Vec::new();
        for c in columns {
            let at = fields.iter().position(|f| f.name == c.text);
            // A column naming no field of the row record: D-UNKNOWN-NAME,
            // as `Foe.r` read is (part 12 Revision 47).
            if at.is_none() {
                let ty = self.decls.records.name(record.0).to_owned();
                let names = fields.iter().map(|f| f.name);
                let near: Vec<String> = crate::nearest::closest(c.text, names)
                    .into_iter()
                    .map(|m| format!("{ty}.{m}"))
                    .collect();
                let at = super::members::ident_origin(origin, c.span);
                return Err(self.unknown_named(&format!("{ty}.{}", c.text), &near, at));
            }
            let ty = at.and_then(|i| self.decls.ty(&fields[i].ty));
            let (Some(i), Some(ty)) = (at, ty) else {
                return Err(self.gap(origin, format!("a column with no type: {}", c.text)));
            };
            ixs.push(FieldIx(i as u32));
            types.push(ty);
        }
        let mut done = Vec::new();
        let mut failed = None;
        for r in rows {
            if r.cells.len() != columns.len() {
                failed = Some(self.row_count(r, name, columns));
                continue;
            }
            let mut cells = Vec::new();
            for ((cell, ty), col) in r.cells.iter().zip(&types).zip(columns) {
                let site = Site::cell(col.text, name, cell.origin.span);
                // The column is D-TABLE-PAYLOAD-UNION, the post-pass's:
                // its cells say nothing more (rulings ▸ Fortieth round 13).
                if self.has_payload(ty) {
                    self.payload_quiet.insert(cell.origin);
                }
                match self.checked(cell, Want::Exactly(ty.clone(), site)) {
                    Ok(e) => cells.push(e),
                    Err(why) => failed = Some(why),
                }
            }
            done.push(TableRow {
                name: r.name.map(|n| n.text.to_owned()),
                origin: r.origin,
                cells,
            });
        }
        if let Some(why) = failed {
            return Err(why);
        }
        if let Some(t) = prog.tables.get_mut(id as usize) {
            t.columns = ixs;
            t.rows = done;
        }
        Ok(())
    }

    /// Raster `name`: what it moves, and each band's lines and value.
    pub(super) fn raster(
        &mut self,
        origin: Origin,
        name: &str,
        target: &str,
        bands: &[Band<'a>],
        prog: &mut Program,
    ) -> Result<(), Reported> {
        self.label = format!("raster {name}");
        let Some(slot) = prog.rasters.iter().position(|r| r.name == name) else {
            return Ok(());
        };
        let (target, ty) = match target {
            "scroll.x" => (RasterTarget::ScrollX, Type::U8),
            "scroll.y" => (RasterTarget::ScrollY, Type::U8),
            "show" => (RasterTarget::Show, Type::BOOL),
            // D-RASTER-TARGET, today's checker's.
            _ => return Err(self.gap(origin, format!("a band with no target: {target}"))),
        };
        self.frame.region = Region::Band;
        let mut done = Vec::new();
        let mut failed = None;
        for b in bands {
            let line = |v: Option<i64>| v.and_then(|v| u8::try_from(v).ok());
            let site = Site::named("band", name, b.origin.span);
            let value = self.checked(&b.value, Want::Exactly(ty.clone(), site));
            match (line(b.from), line(b.to), value) {
                (Some(from), Some(to), Ok(value)) => done.push(IrBand {
                    origin: b.origin,
                    from,
                    to,
                    value,
                }),
                (_, _, Err(why)) => failed = Some(why),
                _ => failed = Some(self.band_lines(name, b)),
            }
        }
        self.frame.region = Region::Body;
        if let Some(why) = failed {
            return Err(why);
        }
        prog.rasters[slot] = RasterDecl {
            name: name.to_owned(),
            origin,
            target,
            bands: done,
        };
        Ok(())
    }

    /// D-LITERAL-RANGE at the first of band `b`'s lines past a `u8`, the
    /// scanline's type (part 12 Revision 48); a gap where neither is.
    fn band_lines(&mut self, raster: &str, b: &Band<'a>) -> Reported {
        let past = [b.from, b.to]
            .into_iter()
            .zip(b.lines_at)
            .find_map(|(v, at)| Some((v?, at?)).filter(|(v, _)| u8::try_from(*v).is_err()));
        let Some((_, span)) = past else {
            return self.gap(b.origin, "a band's lines past a u8".to_owned());
        };
        let at = Origin { span, ..b.origin };
        let place = format!("the lines of raster {raster}");
        let d = self
            .catalog(
                ldh_diag::Code::LiteralRange,
                at,
                &[
                    ("value", self.text(at)),
                    ("ty", "u8"),
                    ("max", "255"),
                    ("place", &place),
                ],
            )
            .with_remedy("write a line from 0 to 144, the screen's");
        self.report(d)
    }
}

/// Each raster of the program, by name (a raster's id is its place in name
/// order, as every other declaration's is, decls.rs), its target and bands
/// filled when it is elaborated.
pub(super) fn rasters(core: &super::super::stmt::Program<'_>) -> Vec<RasterDecl> {
    let mut out: Vec<RasterDecl> = core
        .files
        .iter()
        .flatten()
        .filter(|i| matches!(i.body, super::super::stmt::ItemBody::Raster { .. }))
        .filter_map(|i| {
            Some(RasterDecl {
                name: i.name?.text.to_owned(),
                origin: i.origin,
                target: RasterTarget::ScrollX,
                bands: Vec::new(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name);
    out
}
