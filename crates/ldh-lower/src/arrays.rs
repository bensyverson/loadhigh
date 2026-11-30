//! Arrays of scalars (patterns.md Errata 46): a `var` array's elements
//! one after another in WRAM, a constant one's (a top-level `let`) in ROM
//! as a table. An element at a constant index is the leaf at that index,
//! a place like any other; at a computed one it is read by `LoadAt` and
//! written by `StoreAt`, the index one byte. std.sound's image and its
//! period table are such arrays (04 §7a). An array parameter's element at
//! a computed index is read through its pointer (array_args.rs).

use ldh_ir::ast::{self, ExprKind, Name, Origin, PlaceBase, PlaceSeg};
use ldh_ir::lir::{ArrayAt, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::array_args::Indexed;
use crate::code::Lower;
use crate::composite::array_of;
use crate::refs::Held as HeldRef;

/// Whether an operand can be `LoadAt`'s destination or `StoreAt`'s
/// source as it is: its byte moves through `A` alone.
fn direct(o: &Operand) -> bool {
    matches!(o, Operand::Tmp { .. } | Operand::Abs { .. })
}

impl Lower<'_> {
    /// The constant index of `index`, where it folds, checked against the
    /// array's length.
    fn constant_index(
        &self,
        index: &ast::Expr,
        len: u32,
        o: &Origin,
    ) -> Result<Option<usize>, LowerError> {
        let Some(v) = crate::fold::fold(self.m.p, index) else {
            return Ok(None);
        };
        match usize::try_from(v.raw()) {
            Ok(i) if (i as u64) < u64::from(len) => Ok(Some(i)),
            _ => Err(self.unsupported("an index past its array", o)),
        }
    }

    /// Where the array `base` names is, for a computed index: a `var`'s
    /// address, or a constant's table (a global's id until program.rs
    /// numbers the tables).
    fn array_at(&self, base: &ast::Expr, o: &Origin) -> Result<ArrayAt, LowerError> {
        let ExprKind::Name(Name::Global(g)) = base.kind else {
            let what = format!(
                "a computed index into {}",
                crate::naming::expr_kind(&base.kind)
            );
            return Err(self.unsupported(&what, o));
        };
        if let Some(slot) = self.statics.vars.get(&g.0) {
            return Ok(ArrayAt::Ram(slot.offset));
        }
        if self.is_rom_table(g) {
            Ok(ArrayAt::Rom(g.index()))
        } else {
            Err(self.unsupported("a top-level `let` it cannot fold", o))
        }
    }

    /// Whether global `g` is a constant whose bytes are a table in ROM: not
    /// a `var`, nor a `let` that does not fold, which power-on computes into
    /// a work RAM cell (power_on.rs).
    pub(crate) fn is_rom_table(&self, g: ast::GlobalId) -> bool {
        !self.statics.vars.contains_key(&g.0)
            && self.m.p.globals[g.index()]
                .value
                .as_ref()
                .and_then(|v| crate::composite::fold_leaves_in(self.m.p, v, self.m.refs))
                .is_some()
    }

    /// The one-byte index operand.
    fn index_operand(&mut self, index: &ast::Expr, o: &Origin) -> Result<Operand, LowerError> {
        let i = self.expr(index)?;
        if i.ty().bytes() != 1 {
            return Err(self.unsupported("an index wider than a byte", o));
        }
        Ok(i)
    }

    /// The index operand of a `LoadAt` or `StoreAt`: a byte or a `u16`
    /// (a table past 256 rows, 06 Revision 1850).
    fn wide_index_operand(&mut self, index: &ast::Expr, o: &Origin) -> Result<Operand, LowerError> {
        let i = self.expr(index)?;
        if i.ty().bytes() != 1 && i.ty() != Scalar::U16 {
            return Err(self.unsupported("an index wider than a u16", o));
        }
        Ok(i)
    }

    /// Whether `base` names an array a computed index reaches through the
    /// cursor: an owner's or a scene's field, or a script's local, a walk's
    /// copy excepted (snapshots.rs). A call's local or parameter has its
    /// frame's rows (array_args.rs).
    fn through_leaves(&self, base: &ast::Expr) -> bool {
        match base.kind {
            ExprKind::Name(Name::OwnerField(_) | Name::SceneField(..)) => true,
            ExprKind::Name(Name::Local(_)) => !self.framed() && self.snapshot_at(base).is_none(),
            _ => false,
        }
    }

    /// `dst = base[index]`.
    pub(crate) fn index_into(
        &mut self,
        base: &ast::Expr,
        index: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        // A declared pool's subscript: a reference (chains.rs).
        if crate::pool_params::is_pool(&base.ty)
            || matches!(base.kind, ExprKind::Name(ast::Name::Pool(_)))
        {
            return self.pool_index(base, index, dst, o);
        }
        // Not the one scalar `array_of` counts: read as the reference the
        // element holds.
        if self.holds_ref_elements(base, index) {
            let parts = self.ref_element(base, index, o)?;
            let src = self.held_value(HeldRef::of_leaves(&parts)?, o)?;
            self.op(o, Op::Copy { dst, src });
            return Ok(());
        }
        // Below a field or an index, or into an array of records, unions
        // or arrays: a chain (indexed.rs). So too an owner's, a scene's or
        // a script's array at a computed index, whose place only its
        // leaves tell.
        if !matches!(base.kind, ExprKind::Name(_))
            || array_of(&base.ty).is_none()
            || (self.through_leaves(base) && crate::fold::fold(self.m.p, index).is_none())
        {
            let (root, mut segs) = crate::indexed::walk(base);
            segs.push(crate::indexed::Seg::Index(&base.ty, index));
            self.chain_value(root, &segs, Some(dst), o)?;
            return Ok(());
        }
        let (_, len) = array_of(&base.ty).ok_or_else(|| {
            let what = format!("an index into {}", crate::naming::shape(&base.ty));
            self.unsupported(&what, o)
        })?;
        if let Some(i) = self.constant_index(index, len, o)? {
            let ExprKind::Name(n) = &base.kind else {
                let what = format!("an index into {}", crate::naming::expr_kind(&base.kind));
                return Err(self.unsupported(&what, o));
            };
            let parts = self.name_parts(n, &base.ty, o)?;
            let src = parts
                .get(i)
                .cloned()
                .ok_or_else(|| LowerError::Internal("an array's leaves".into()))?;
            self.op(o, Op::Copy { dst, src });
            return Ok(());
        }
        let array = match self.framed_array(base, o)? {
            Some(Indexed::Through { ptr, cursor }) => {
                let mark = self.next_temp;
                let index = self.index_operand(index, o)?;
                self.load_through(o, (ptr, cursor), index, dst)?;
                self.next_temp = mark;
                return Ok(());
            }
            Some(Indexed::At(a)) => a,
            None => match self.snapshot_at(base) {
                Some(a) => a,
                None => self.array_at(base, o)?,
            },
        };
        let mark = self.next_temp;
        let index = self.wide_index_operand(index, o)?;
        if direct(&dst) {
            self.op(o, Op::LoadAt { dst, array, index });
        } else {
            let t = self.temp_of(dst.ty(), o)?;
            self.op(
                o,
                Op::LoadAt {
                    dst: t.clone(),
                    array,
                    index,
                },
            );
            self.op(o, Op::Copy { dst, src: t });
        }
        self.next_temp = mark;
        Ok(())
    }

    /// Whether `base[index]` is an element of an array of checked references,
    /// which is two leaves (its address and generation; refs.rs). A
    /// top-level `let` at a computed index is not read so: it has no layout
    /// with generations, so it takes the one-leaf path, which refuses it as
    /// a constant it cannot fold.
    pub(crate) fn holds_ref_elements(&self, base: &ast::Expr, index: &ast::Expr) -> bool {
        let constant_table = matches!(base.kind, ExprKind::Name(Name::Global(g))
            if !self.statics.vars.contains_key(&g.0))
            && crate::fold::fold(self.m.p, index).is_none();
        matches!(&base.ty, ast::Type::Array(elem, _) if self.checked_ref(elem)) && !constant_table
    }

    /// The leaves of `base[index]`, one of [`Self::holds_ref_elements`],
    /// found as a record array's element is (indexed.rs).
    pub(crate) fn ref_element(
        &mut self,
        base: &ast::Expr,
        index: &ast::Expr,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let (root, mut segs) = crate::indexed::walk(base);
        segs.push(crate::indexed::Seg::Index(&base.ty, index));
        self.chain_value(root, &segs, None, o)
    }

    /// `place = value` where the place is a `var` array's element at a
    /// computed index; false, doing nothing, for any other place.
    pub(crate) fn assign_at(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<bool, LowerError> {
        let [PlaceSeg::Index { base_ty, index }] = place.segs.as_slice() else {
            return Ok(false);
        };
        let Some((_, len)) = array_of(base_ty) else {
            return Ok(false);
        };
        if self.constant_index(index, len, o)?.is_some() {
            return Ok(false);
        }
        let PlaceBase::Name(Name::Global(g)) = place.base else {
            let what = match &place.base {
                PlaceBase::Name(n) => crate::naming::name_kind(n),
                PlaceBase::ActorField { .. } => "another actor's field".to_owned(),
            };
            let what = format!("a write at a computed index into {what}");
            return Err(self.unsupported(&what, o));
        };
        let array = self
            .statics
            .vars
            .get(&g.0)
            .map(|s| s.offset)
            .ok_or_else(|| self.unsupported("an index into this array", o))?;
        let mark = self.next_temp;
        // The index first, as 04 reads left to right (Revision 999): a
        // statement that can run an effectful default has it copied
        // (pinned.rs), so the value cannot move it.
        let index = self.wide_index_operand(index, o)?;
        let mut src = self.expr(value)?;
        if !direct(&src) && !matches!(src, Operand::Imm { .. }) {
            let t = self.temp_of(src.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src,
                },
            );
            src = t;
        }
        self.op(o, Op::StoreAt { array, index, src });
        self.next_temp = mark;
        Ok(true)
    }
}

/// What a constant table in ROM holds: a top-level `let`'s leaves
/// (`LoadAt` of an array of scalars, or `TableAddr` for a chain into one
/// holding records or arrays; table_rows.rs), or a table's rows
/// (`TableAddr`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Global(usize),
    Table(usize),
    /// ldh-tables' `SIN`, 256 `fx` entries (a `sin` or `cos` read at run
    /// time), named by [`SIN_TABLE`] until [`number_tables`] numbers it.
    Sin,
    /// ldh-tables' `ATAN`, 256 `u8` entries (an `angle_of` or `aim`),
    /// named by [`ATAN_TABLE`] until [`number_tables`] numbers it.
    Atan,
}

/// The `Rom` index of a `LoadAt` of the `SIN` table until
/// [`number_tables`] numbers it, past any top-level `let`'s id.
pub(crate) const SIN_TABLE: usize = usize::MAX;

/// [`SIN_TABLE`]'s counterpart for the `ATAN` table.
pub(crate) const ATAN_TABLE: usize = usize::MAX - 1;

impl Held {
    /// The `table` a `TableAddr` of this holds until [`number_tables`]
    /// numbers it: a table's id, or a top-level `let`'s id past the
    /// program's tables (LIR has one index for both once numbered).
    pub(crate) fn key(self, p: &ast::Program) -> usize {
        match self {
            Held::Table(t) => t,
            Held::Global(g) => p.tables.len() + g,
            // Read by `LoadAt` only, never through a cursor.
            Held::Sin => SIN_TABLE,
            Held::Atan => ATAN_TABLE,
        }
    }

    /// The holder a `TableAddr`'s unnumbered `table` names ([`Self::key`]).
    fn of_key(p: &ast::Program, key: usize) -> Self {
        match key.checked_sub(p.tables.len()) {
            Some(g) => Held::Global(g),
            None => Held::Table(key),
        }
    }
}

/// The constant arrays and tables the code reads at a computed index,
/// each its bytes, low byte first, in first-read order; each `LoadAt` of
/// one renumbered from its global's id, and each `TableAddr` from its
/// table's, to its table's index; folded in the program's reference form
/// `refs`.
pub(crate) fn number_tables(
    p: &ast::Program,
    refs: crate::refs::RefForm,
    code: &mut [crate::code::ScriptCode],
    descs: &mut [ldh_ir::lir::TextDesc],
) -> Result<Vec<Vec<u8>>, LowerError> {
    let mut held: Vec<Held> = Vec::new();
    let mut tables = Vec::new();
    let mut number = |key: Held, n: &mut usize| -> Result<(), LowerError> {
        *n = match held.iter().position(|x| *x == key) {
            Some(n) => n,
            None => {
                let bytes = match key {
                    Held::Global(g) => global_bytes(p, g, refs),
                    Held::Table(t) => {
                        crate::table_rows::table_bytes(p, ast::TableId(t as u32), refs)
                    }
                    Held::Sin => Some(sin_bytes()),
                    Held::Atan => Some(ldh_tables::ATAN.to_vec()),
                }
                .ok_or_else(|| LowerError::Internal("a table it cannot fold".into()))?;
                held.push(key);
                tables.push(bytes);
                held.len() - 1
            }
        };
        Ok(())
    };
    for c in code.iter_mut() {
        for b in &mut c.blocks {
            for op in &mut b.ops {
                let (key, n) = match op {
                    Op::LoadAt {
                        array: ArrayAt::Rom(g),
                        ..
                    } if *g == SIN_TABLE => (Held::Sin, g),
                    Op::LoadAt {
                        array: ArrayAt::Rom(g),
                        ..
                    } if *g == ATAN_TABLE => (Held::Atan, g),
                    Op::LoadAt {
                        array: ArrayAt::Rom(g),
                        ..
                    } => (Held::Global(*g), g),
                    Op::TableAddr { table, .. } => (Held::of_key(p, *table), table),
                    // A block copy's source is a top-level `let`.
                    Op::CopyTable { table, .. } => (Held::Global(*table), table),
                    _ => continue,
                };
                number(key, n)?;
            }
        }
    }
    // A stored text's element hole reads its table when shown
    // (text_elems.rs).
    for piece in descs.iter_mut().flatten() {
        if let ldh_ir::lir::DescPiece::Elem {
            at:
                ldh_ir::lir::ElemAt {
                    base: ldh_ir::lir::ElemBase::Table(n),
                    ..
                },
            ..
        } = piece
        {
            number(Held::of_key(p, *n), n)?;
        }
    }
    Ok(tables)
}

/// The `SIN` table's entries, two bytes each, low byte first.
fn sin_bytes() -> Vec<u8> {
    (0..=255u8)
        .flat_map(|a| (ldh_tables::SIN.at(a).raw() as i16).to_le_bytes())
        .collect()
}

/// A top-level `let` array's elements' bytes, low byte first.
fn global_bytes(p: &ast::Program, g: usize, refs: crate::refs::RefForm) -> Option<Vec<u8>> {
    let values = p.globals[g]
        .value
        .as_ref()
        .and_then(|v| crate::composite::fold_leaves_in(p, v, refs))?;
    let mut bytes = Vec::new();
    for v in values {
        for i in 0..v.ty().bytes() {
            bytes.push(((v.raw() >> (8 * i)) & 0xFF) as u8);
        }
    }
    Some(bytes)
}

/// The effect player's tables follow the constant arrays: each of its
/// `LoadAt`s of table k reads table `first + k`.
pub(crate) fn move_tables(code: &mut crate::code::ScriptCode, first: usize) {
    for b in &mut code.blocks {
        for op in &mut b.ops {
            if let Op::LoadAt {
                array: ArrayAt::Rom(k),
                ..
            }
            | Op::TableAddr { table: k, .. }
            | Op::CopyTable { table: k, .. } = op
            {
                *k += first;
            }
        }
    }
}
