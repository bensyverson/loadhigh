//! Tables (03 ▸ Tables; patterns.md Errata 240): a ROM array of the row
//! record, each row its record's leaves (composite.rs) folded from its
//! cells, a field no column names from its default. A table read at
//! constant rows is those folded leaves, constants; at a computed row, the
//! value cursor is pointed at the table (`TableAddr`, ldh-gb's `Table<n>`,
//! kept in ROM0) and the chain's index moves it on, as for an array of
//! records in WRAM (indexed.rs). A row value (`t.Row`) reading a field is
//! the table's subscript by it, and a row standing for its record is the
//! whole row. As for an array, the ROM does not check the row, which the
//! interpreter does.

use ldh_ir::ast::{self, ExprKind, FieldIx, Name, Origin, TableId};
use ldh_ir::lir::{Op, Operand};
use ldh_tables::{Scalar, Value};

use crate::LowerError;
use crate::arrays::Held;
use crate::code::Lower;
use crate::composite::{field_range, fold_leaves_in, is_array, is_composite, leaves, start_leaves};
use crate::indexed::{Cursor, Seg};
use crate::refs::RefForm;

/// Table `t`'s type as a value: an array of its row record as long as its
/// rows (the elaborator's `table_value`).
pub(crate) fn table_type(p: &ast::Program, t: TableId) -> ast::Type {
    let d = &p.tables[t.index()];
    ast::Type::Array(Box::new(ast::Type::Record(d.record)), d.rows.len() as u32)
}

/// Table `t`'s rows' leaves' values, row after row, or None where a cell
/// or a default does not fold.
pub(crate) fn table_values(p: &ast::Program, t: TableId, refs: RefForm) -> Option<Vec<Value>> {
    let d = &p.tables[t.index()];
    let record = &p.records[d.record.index()];
    let mut out = Vec::new();
    for row in &d.rows {
        for (fi, f) in record.fields.iter().enumerate() {
            let cell = d
                .columns
                .iter()
                .position(|c| c.index() == fi)
                .and_then(|j| row.cells.get(j));
            let mut v = match cell.or(f.default.as_ref()) {
                Some(e) => fold_leaves_in(p, e, refs)?,
                None => start_leaves(p, &f.ty, refs)?,
            };
            // A wide text leaf (a saved var's record reached this one, so
            // the row's cell holds a glyph run's room): the fold gives its
            // narrow head, and the rest of the run's bytes is zeros.
            let range = field_range(
                p,
                &ast::Type::Record(d.record),
                ast::FieldIx(fi as u32),
                refs,
            )?;
            if f.ty == ast::Type::Text && v.len() < range.len() {
                v.resize(range.len(), Value::new(0, Scalar::U8));
            }
            if v.len() != range.len() {
                return None;
            }
            out.extend(v);
        }
    }
    Some(out)
}

/// Table `t` as its bytes in ROM, each leaf low byte first.
pub(crate) fn table_bytes(p: &ast::Program, t: TableId, refs: RefForm) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for v in table_values(p, t, refs)? {
        for i in 0..v.ty().bytes() {
            bytes.push(((v.raw() >> (8 * i)) & 0xFF) as u8);
        }
    }
    Some(bytes)
}

/// Whether a field read of `base` is an actor's, through whatever names it.
fn actor_root(base: &ast::Expr) -> bool {
    !is_composite(&base.ty)
        && !matches!(base.ty, ast::Type::Row(..) | ast::Type::TileProps)
        && !matches!(base.kind, ExprKind::Call(_))
}

impl Lower<'_> {
    /// The leaves a chain's root gives `resolve`: a table's, or a
    /// top-level `let`'s (Errata 297), through `cursor` pointed at its
    /// bytes in ROM where the chain has a computed index, else the root's
    /// own.
    pub(crate) fn chain_root(
        &mut self,
        root: &ast::Expr,
        segs: &[Seg<'_>],
        cursor: Cursor,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let held = match root.kind {
            ExprKind::Name(Name::Table(t)) if !self.computed(segs) => {
                return self.table_parts(t, o);
            }
            ExprKind::Name(Name::Table(t)) => Held::Table(t.index()),
            ExprKind::Name(Name::Global(g))
                if !self.statics.vars.contains_key(&g.0) && self.computed(segs) =>
            {
                let d = &self.m.p.globals[g.index()];
                let folds = d
                    .value
                    .as_ref()
                    .and_then(|v| crate::composite::fold_leaves_in(self.m.p, v, self.m.refs))
                    .is_some();
                if !folds {
                    return Err(self.unsupported("a top-level `let` it cannot fold", o));
                }
                Held::Global(g.index())
            }
            // A script's local, which a computed index needs a place for
            // (held.rs).
            ExprKind::Name(ref n @ Name::Local(_)) if self.computed(segs) => {
                let parts = self.parts_unpinned(root)?;
                return Ok(self.indexable(n, &root.ty, parts));
            }
            // An actor's array, or what a computed index reaches into: its
            // leaves where they lie, not copied out of a reference.
            ExprKind::Field { ref base, field }
                if actor_root(base) && (is_array(&root.ty) || self.computed(segs)) =>
            {
                return match base.kind {
                    ExprKind::Name(Name::SelfActor) => self.field_parts(base, field, o),
                    _ => self.actor_field_raw(base, field),
                };
            }
            // A root is an address the cursor is set from, never a value
            // read: pinning (pinned.rs) would copy its first byte into a
            // temporary.
            _ => return self.parts_unpinned(root),
        };
        let at = self.cursor(cursor)?;
        self.op(
            o,
            Op::TableAddr {
                dst: at,
                table: held.key(self.m.p),
            },
        );
        let ty = match held {
            Held::Table(t) => table_type(self.m.p, TableId(t as u32)),
            Held::Global(_) => root.ty.clone(),
            Held::Sin | Held::Atan => {
                return Err(LowerError::Internal("a cursor into SIN or ATAN".into()));
            }
        };
        let row = leaves(self.m.p, &ty, self.m.refs)
            .ok_or_else(|| self.unsupported("a constant whose type has no leaves", o))?;
        Ok(row
            .iter()
            .map(|l| Operand::Ind {
                ptr: at,
                offset: l.rel,
                ty: l.ty,
            })
            .collect())
    }

    /// Table `t`'s rows as constants.
    pub(crate) fn table_parts(&self, t: TableId, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let values = table_values(self.m.p, t, self.m.refs)
            .ok_or_else(|| self.unsupported("a table cell it cannot fold", o))?;
        Ok(values
            .into_iter()
            .map(|v| Operand::Imm {
                value: v.raw(),
                ty: v.ty(),
            })
            .collect())
    }

    /// Row `row`'s record of table `t`, or its field `field`: the table's
    /// subscript by the row.
    pub(crate) fn row_parts(
        &mut self,
        t: TableId,
        row: &ast::Expr,
        field: Option<FieldIx>,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let ty = table_type(self.m.p, t);
        let record = ast::Type::Record(self.m.p.tables[t.index()].record);
        let (root, segs) = row_chain(t, &ty, &record, row, field);
        self.chain_value(&root, &segs, None, o)
    }

    /// [`Self::row_parts`]'s leaves where they lie, where the row is
    /// computed (computed_copies.rs); None for a constant one.
    pub(crate) fn row_in_place(
        &mut self,
        t: TableId,
        row: &ast::Expr,
        field: Option<FieldIx>,
        o: &Origin,
    ) -> Result<Option<Vec<Operand>>, LowerError> {
        let ty = table_type(self.m.p, t);
        let record = ast::Type::Record(self.m.p.tables[t.index()].record);
        let (root, segs) = row_chain(t, &ty, &record, row, field);
        if !self.computed(&segs) {
            return Ok(None);
        }
        self.chain_in_place(&root, &segs, o).map(Some)
    }
}

/// Row `row` of table `t` (of type `ty`, its rows `record`), or its field
/// `field`, as a chain below the table.
fn row_chain<'e>(
    t: TableId,
    ty: &'e ast::Type,
    record: &'e ast::Type,
    row: &'e ast::Expr,
    field: Option<FieldIx>,
) -> (ast::Expr, Vec<Seg<'e>>) {
    let root = ast::Expr {
        ty: ty.clone(),
        origin: row.origin,
        kind: ExprKind::Name(Name::Table(t)),
    };
    let mut segs = vec![Seg::Index(ty, row)];
    if let Some(f) = field {
        segs.push(Seg::Field(record, f));
    }
    (root, segs)
}
