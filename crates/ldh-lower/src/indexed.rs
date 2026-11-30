//! Arrays of records, unions and arrays (patterns.md Errata 171): a chain
//! of fields and indexes below one place (`song.patterns[p].parts[v]
//! .steps[s].note`). The array's elements lie one after another, each its
//! element type's leaves (composite.rs), so an element at a constant index
//! is the slice of leaves there, a place like any other; at a computed one
//! a cursor, two bytes in WRAM, is set to the array's first byte plus the
//! index times the element's size, by 16-bit sums that carry into the high
//! byte (the music app's Song is 1,211 bytes, across pages), and the
//! element's leaves are read and written through it (`Ind`). A further
//! computed index moves the same cursor on. A place's chain sets the
//! place cursor, a value's the value cursor, so a whole element copies
//! from one to the other.
//!
//! Nothing that can run code stands between a cursor's setting and its
//! last read: every computed index of a chain is evaluated first, a value
//! read through the value cursor is copied out at once (a later index or
//! argument may set it again), an assignment to a place through the
//! place cursor evaluates its value before setting it, and an `&`
//! argument through a cursor has its address taken as it is evaluated
//! (scratch_args.rs ▸ address_store; review rv167 F1, Errata 221). No callee
//! runs between, so one pair of cursors serves the whole program. As for an
//! array of scalars, the ROM does not check the index, which the
//! interpreter does.

use ldh_ir::ast::{self, ExprKind, FieldIx, Origin, PlaceBase, PlaceSeg};
use ldh_ir::lir::{Arith, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::calls::shifted;
use crate::code::Lower;
use crate::composite::{Leaf, field_range, has_compound_array, leaves, size};

/// The place cursor's word.
pub(crate) const CURSOR_PLACE: &str = "wCursorP";
/// The value cursor's word.
pub(crate) const CURSOR_VALUE: &str = "wCursorV";

thread_local! {
    /// Whether the pass met code that needs cursors it laid out none of.
    static MISSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a pass met such code since the last call.
pub(crate) fn take_missed() -> bool {
    MISSED.with(|m| m.replace(false))
}

/// Whether the declarations alone say the program can need the cursors: an
/// array of records, unions or arrays, a record or union holding an array
/// (a chain's computed index lands below a field), or a table. Code can
/// need them where no declaration does, a computed write into a local or
/// a field array say, which only its lowering tells (program.rs).
pub(crate) fn needs_cursors(p: &ast::Program) -> bool {
    let fields = p
        .records
        .iter()
        .flat_map(|r| r.fields.iter().map(|f| &f.ty))
        .chain(
            p.unions
                .iter()
                .flat_map(|u| &u.variants)
                .flat_map(|v| v.fields.iter().map(|f| &f.ty)),
        );
    let held = fields.clone().any(crate::composite::is_array);
    let declared = fields
        .chain(p.globals.iter().map(|g| &g.ty))
        .chain(
            p.kinds
                .iter()
                .flat_map(|k| k.fields.iter().map(|f| &f.decl.ty)),
        )
        .chain(p.scenes.iter().flat_map(|s| s.fields.iter().map(|f| &f.ty)))
        .chain(
            p.callables
                .iter()
                .flat_map(|c| c.params.iter().map(|p| &p.ty)),
        )
        .any(has_compound_array);
    // A table's rows at a computed index are read through the value
    // cursor (table_rows.rs).
    held || declared || !p.tables.is_empty()
}

/// One step of a chain below its root.
#[derive(Clone, Copy)]
pub(crate) enum Seg<'e> {
    /// A field of the record (or vector) of type `.0`.
    Field(&'e ast::Type, FieldIx),
    /// An element of the array of type `.0`.
    Index(&'e ast::Type, &'e ast::Expr),
}

/// Which cursor a chain sets.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cursor {
    Place,
    Value,
}

/// Whether `parts`, an array's leaves, lie one element after another from
/// the first, in the same address space, as the cursor's arithmetic takes
/// them to: an array literal's lie wherever its values do. A constant or a
/// temporary is no place at all.
fn side_by_side(parts: &[Operand], element: &[Leaf], stride: u16) -> bool {
    let Some(first) = parts.first() else {
        return true;
    };
    parts.chunks(element.len()).zip(0u16..).all(|(one, i)| {
        one.iter().zip(element).all(|(part, leaf)| {
            let from = i.wrapping_mul(stride).wrapping_add(leaf.rel);
            shifted(first, from, part.ty()).as_ref() == Some(part)
        })
    })
}

/// `e` as its root and the fields and indexes below it, outermost last,
/// where it holds an index; None for any other expression.
pub(crate) fn chain(e: &ast::Expr) -> Option<(&ast::Expr, Vec<Seg<'_>>)> {
    let (root, segs) = walk(e);
    segs.iter()
        .any(|s| matches!(s, Seg::Index(..)))
        .then_some((root, segs))
}

/// `e` as its root and the fields and indexes below it, outermost last
/// (none for an expression that is neither).
pub(crate) fn walk(e: &ast::Expr) -> (&ast::Expr, Vec<Seg<'_>>) {
    let mut segs = Vec::new();
    let mut at = e;
    loop {
        match &at.kind {
            ExprKind::Index { base, index } if crate::composite::is_array(&base.ty) => {
                segs.push(Seg::Index(&base.ty, index));
                at = base;
            }
            ExprKind::Field { base, field }
                if crate::composite::is_composite(&base.ty)
                    && crate::calls::user_call(base).is_none()
                    && !matches!(base.kind, ExprKind::Call(_)) =>
            {
                segs.push(Seg::Field(&base.ty, *field));
                at = base;
            }
            _ => break,
        }
    }
    segs.reverse();
    (at, segs)
}

/// The segments of a place.
pub(crate) fn place_segs(p: &ast::Place) -> Vec<Seg<'_>> {
    p.segs
        .iter()
        .map(|s| match s {
            PlaceSeg::Field { base_ty, field } => Seg::Field(base_ty, *field),
            PlaceSeg::Index { base_ty, index } => Seg::Index(base_ty, index),
        })
        .collect()
}

impl Lower<'_> {
    /// Whether an index of `segs` does not fold to a constant.
    pub(crate) fn computed(&self, segs: &[Seg<'_>]) -> bool {
        segs.iter().any(|s| match s {
            Seg::Index(_, i) => crate::fold::fold(self.m.p, i).is_none(),
            Seg::Field(..) => false,
        })
    }

    /// Each computed index of `segs` as a one-byte operand, or a `u16`
    /// one (a table past 256 rows, 06 Revision 1135), evaluated before any
    /// cursor is set (None for a constant one).
    pub(crate) fn chain_indexes(
        &mut self,
        segs: &[Seg<'_>],
        o: &Origin,
    ) -> Result<Vec<Option<Operand>>, LowerError> {
        let mut out = Vec::new();
        for s in segs {
            out.push(match s {
                Seg::Index(_, i) if crate::fold::fold(self.m.p, i).is_none() => {
                    let v = self.expr(i)?;
                    if v.ty().bytes() != 1 && v.ty() != Scalar::U16 {
                        return Err(self.unsupported("an index wider than a byte", o));
                    }
                    Some(v)
                }
                _ => None,
            });
        }
        Ok(out)
    }

    /// The leaves `segs` reach from `parts`, the root's leaves, with the
    /// computed indexes `indexes` ([`Self::chain_indexes`]), setting
    /// `cursor` for each.
    pub(crate) fn resolve(
        &mut self,
        mut parts: Vec<Operand>,
        segs: &[Seg<'_>],
        indexes: &[Option<Operand>],
        cursor: Cursor,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        for (seg, ix) in segs.iter().zip(indexes) {
            match *seg {
                Seg::Field(base_ty, f) => {
                    let range = field_range(self.m.p, base_ty, f, self.m.refs)
                        .filter(|r| r.end <= parts.len())
                        .ok_or_else(|| self.unsupported("this field of a record or vector", o))?;
                    parts = parts[range].to_vec();
                }
                Seg::Index(base_ty, index) => {
                    let ast::Type::Array(elem, n) = base_ty else {
                        let what = format!("an index into {}", crate::naming::shape(base_ty));
                        return Err(self.unsupported(&what, o));
                    };
                    let el = leaves(self.m.p, elem, self.m.refs).ok_or_else(|| {
                        let why = crate::naming::unlaid(self.m.p, elem, self.m.refs);
                        self.unsupported(&format!("an array whose element is {why}"), o)
                    })?;
                    let k = el.len();
                    if parts.len() != k * *n as usize {
                        return Err(LowerError::Internal("an array's leaves".into()));
                    }
                    parts = match ix {
                        None => {
                            let i = crate::fold::fold(self.m.p, index)
                                .and_then(|v| usize::try_from(v.raw()).ok())
                                .filter(|&i| i < *n as usize)
                                .ok_or_else(|| self.unsupported("an index past its array", o))?;
                            parts[i * k..(i + 1) * k].to_vec()
                        }
                        Some(i) => {
                            if !side_by_side(&parts, &el, size(&el)) {
                                return Err(self.unsupported(
                                    "a computed index into an array held this way (a literal, or a value computed for it)",
                                    o,
                                ));
                            }
                            let at = self.point(&parts[0], i.clone(), size(&el), cursor, o)?;
                            el.iter()
                                .map(|l| Operand::Ind {
                                    ptr: at,
                                    offset: l.rel,
                                    ty: l.ty,
                                })
                                .collect()
                        }
                    };
                }
            }
        }
        Ok(parts)
    }

    /// `cursor`'s word. A pass laid out without the cursors ends here, and
    /// the next lays them out (program.rs).
    pub(crate) fn cursor(&self, cursor: Cursor) -> Result<u16, LowerError> {
        let Some((place, value)) = self.statics.cursors else {
            MISSED.with(|m| m.set(true));
            return Err(LowerError::Internal("code with no cursors".into()));
        };
        Ok(match cursor {
            Cursor::Place => place,
            Cursor::Value => value,
        })
    }

    /// The cursor = the address of `first`, an array's first byte, plus
    /// `index` × `stride`; its address.
    fn point(
        &mut self,
        first: &Operand,
        index: Operand,
        stride: u16,
        cursor: Cursor,
        o: &Origin,
    ) -> Result<u16, LowerError> {
        let at = self.cursor(cursor)?;
        let c = Operand::Abs {
            address: at,
            ty: Scalar::U16,
        };
        let mark = self.next_temp;
        let off = self.scaled(index, stride, o)?;
        let imm = |value: u16| Operand::Imm {
            value: i64::from(value),
            ty: Scalar::U16,
        };
        match *first {
            Operand::Abs { address, .. } => self.op(
                o,
                Op::Bin {
                    op: Arith::Add,
                    dst: c.clone(),
                    a: imm(address),
                    b: off,
                },
            ),
            Operand::Ind { ptr, offset, .. } => {
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: c.clone(),
                        a: Operand::Abs {
                            address: ptr,
                            ty: Scalar::U16,
                        },
                        b: off,
                    },
                );
                if offset != 0 {
                    self.op(
                        o,
                        Op::Bin {
                            op: Arith::Add,
                            dst: c.clone(),
                            a: c.clone(),
                            b: imm(offset),
                        },
                    );
                }
            }
            Operand::Base { .. }
            | Operand::Saved { .. }
            | Operand::Other { .. }
            | Operand::Single { .. } => {
                self.op(
                    o,
                    Op::Addr {
                        dst: at,
                        of: first.clone(),
                    },
                );
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: c.clone(),
                        a: c.clone(),
                        b: off,
                    },
                );
            }
            _ => {
                return Err(self.unsupported(
                    "a computed index into an array held this way (a literal, or a value computed for it)",
                    o,
                ));
            }
        }
        self.next_temp = mark;
        Ok(at)
    }

    /// `index` (one byte, unsigned, or a `u16`) × `stride` as a `u16`
    /// temporary, by shifts and sums.
    pub(crate) fn scaled(
        &mut self,
        index: Operand,
        stride: u16,
        o: &Origin,
    ) -> Result<Operand, LowerError> {
        let t = self.temp_of(Scalar::U16, o)?;
        let (dst, src) = (t.clone(), index);
        self.op(
            o,
            match src.ty() {
                Scalar::U16 => Op::Copy { dst, src },
                _ => Op::Cast { dst, src },
            },
        );
        if stride.is_power_of_two() {
            let n = stride.trailing_zeros() as u8;
            if n > 0 {
                self.op(
                    o,
                    Op::Shift {
                        dst: t.clone(),
                        left: true,
                        n,
                    },
                );
            }
            return Ok(t);
        }
        // A product by a constant: ldh-gb scales it in the registers
        // (arith.rs ▸ scale), where each doubling and add of a chain here
        // was a round trip through memory.
        let r = self.temp_of(Scalar::U16, o)?;
        self.op(
            o,
            Op::Bin {
                op: Arith::Mul,
                dst: r.clone(),
                a: t,
                b: Operand::Imm {
                    value: i64::from(stride),
                    ty: Scalar::U16,
                },
            },
        );
        Ok(r)
    }

    /// A value's chain as its leaves, read through the value cursor and
    /// copied at once into temporaries (or, with one leaf, into `dst`).
    pub(crate) fn chain_value(
        &mut self,
        root: &ast::Expr,
        segs: &[Seg<'_>],
        dst: Option<Operand>,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mark = self.next_temp;
        let computed = self.computed(segs);
        let indexes = self.chain_indexes(segs, o)?;
        let found = self.chain_leaves(root, segs, &indexes, o)?;
        // Through a script-held reference's word, which the next access
        // moves.
        let moves = found
            .iter()
            .any(|l| matches!(l, Operand::Ind { ptr, .. } if self.scratch_ptr(*ptr)));
        if !computed && dst.is_none() && !moves {
            // Places at fixed addresses, which no cursor moves.
            return Ok(found);
        }
        self.next_temp = mark;
        if let Some(dst) = dst {
            let [src] = <[Operand; 1]>::try_from(found)
                .map_err(|_| self.unsupported("a whole record or vector here", o))?;
            self.op(
                o,
                Op::Copy {
                    dst: dst.clone(),
                    src,
                },
            );
            return Ok(vec![dst]);
        }
        self.stage(found, o)
    }

    /// A record's chain as its leaves where they lie, read through the
    /// value cursor and not copied: for an argument passed by its
    /// address, which is taken as the argument is evaluated (calls.rs ▸
    /// store_args, scratch_args.rs ▸ address_store), so a later index or
    /// argument may set the cursor again. The index temporaries are free
    /// again, as the cursor is set.
    pub(crate) fn chain_in_place(
        &mut self,
        root: &ast::Expr,
        segs: &[Seg<'_>],
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mark = self.next_temp;
        let indexes = self.chain_indexes(segs, o)?;
        let found = self.chain_leaves(root, segs, &indexes, o)?;
        self.next_temp = mark;
        Ok(found)
    }

    /// The leaves a value's chain reaches from `root`, through the value
    /// cursor. A top-level `let` of references holds only `none` (no
    /// constant names an actor), and where actors end it has no table with
    /// generations to read, so an element of it is `none`, its indexes
    /// evaluated.
    fn chain_leaves(
        &mut self,
        root: &ast::Expr,
        segs: &[Seg<'_>],
        indexes: &[Option<Operand>],
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        if let ExprKind::Name(ast::Name::Global(g)) = root.kind
            && self.is_rom_table(g)
            && segs.iter().all(|s| matches!(s, Seg::Index(..)))
            && let Some(Seg::Index(ast::Type::Array(elem, _), _)) = segs.last()
            && self.checked_ref(elem)
        {
            let zero = |ty| Operand::Imm { value: 0, ty };
            return Ok(vec![zero(Scalar::U16), zero(Scalar::U8)]);
        }
        let parts = self.chain_root(root, segs, Cursor::Value, o)?;
        self.resolve(parts, segs, indexes, Cursor::Value, o)
    }

    /// `found`'s leaves copied at once into fresh temporaries, a constant
    /// as it is.
    pub(crate) fn stage(
        &mut self,
        found: Vec<Operand>,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mut out = Vec::new();
        for src in found {
            if matches!(src, Operand::Imm { .. }) {
                out.push(src);
                continue;
            }
            let t = self.temp_of(src.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src,
                },
            );
            out.push(t);
        }
        Ok(out)
    }

    /// The leaves of a place below an index, set through the place cursor
    /// (unless its indexes all fold); its indexes evaluated first.
    pub(crate) fn chain_place(&mut self, p: &ast::Place) -> Result<Vec<Operand>, LowerError> {
        let o = &p.origin;
        let segs = place_segs(p);
        let mark = self.next_temp;
        let indexes = self.chain_indexes(&segs, o)?;
        let root = self.indexed_root(p, &segs)?;
        let found = self.resolve(root, &segs, &indexes, Cursor::Place, o)?;
        self.next_temp = mark;
        Ok(found)
    }

    /// The leaves of a place's base, before its segments.
    pub(crate) fn place_root(&mut self, p: &ast::Place) -> Result<Vec<Operand>, LowerError> {
        let base_ty = match p.segs.first() {
            Some(PlaceSeg::Field { base_ty, .. } | PlaceSeg::Index { base_ty, .. }) => {
                base_ty.clone()
            }
            None => p.ty.clone(),
        };
        match &p.base {
            PlaceBase::Name(n) => self.name_parts(n, &base_ty, &p.origin),
            PlaceBase::ActorField { actor, field } => {
                self.actor_place_parts(actor, *field, &p.origin)
            }
        }
    }

    /// Whether a place has an index that does not fold.
    pub(crate) fn place_computed(&self, p: &ast::Place) -> bool {
        self.computed(&place_segs(p))
    }

    /// `place = value` for a place below a computed index: the place's
    /// indexes evaluated first (04 reads left to right, Revision 999),
    /// then the value, then the place cursor set and the stores; a value
    /// that is itself a chain read through the value cursor, leaf for
    /// leaf, with no temporaries (a whole element, however large).
    pub(crate) fn assign_chain(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        let mark = self.next_temp;
        let segs_p = place_segs(place);
        let indexes_p = self.chain_indexes(&segs_p, o)?;
        let src = match chain(value) {
            Some((root, segs)) => {
                let indexes = self.chain_indexes(&segs, o)?;
                let src = self.chain_leaves(root, &segs, &indexes, o)?;
                let root_p = self.indexed_root(place, &segs_p)?;
                let dst = self.resolve(root_p, &segs_p, &indexes_p, Cursor::Place, o)?;
                self.copy_leaves(o, place, dst, src)?;
                self.next_temp = mark;
                return Ok(());
            }
            None if self.checked_ref(&value.ty)
                || crate::composite::is_composite(&value.ty)
                || crate::composite::is_array(&value.ty) =>
            {
                let src = match crate::calls::user_call(value) {
                    Some(c) => self.call_ret(o, c)?,
                    None => self.parts(value)?,
                };
                self.kept(src, o)?
            }
            None => {
                let v = self.expr(value)?;
                self.kept(vec![v], o)?
            }
        };
        let root_p = self.indexed_root(place, &segs_p)?;
        let dst = self.resolve(root_p, &segs_p, &indexes_p, Cursor::Place, o)?;
        self.copy_leaves(o, place, dst, src)?;
        self.next_temp = mark;
        Ok(())
    }

    /// [`Self::place_root`] for a place `segs` index, whose local a computed
    /// index needs a place for (held.rs).
    fn indexed_root(
        &mut self,
        p: &ast::Place,
        segs: &[Seg<'_>],
    ) -> Result<Vec<Operand>, LowerError> {
        let root = self.place_root(p)?;
        Ok(match (&p.base, segs.first()) {
            (PlaceBase::Name(n), Some(Seg::Field(ty, _) | Seg::Index(ty, _)))
                if self.computed(segs) =>
            {
                self.indexable(n, ty, root)
            }
            _ => root,
        })
    }

    /// Each leaf not a constant or a temporary copied into one, so setting
    /// a cursor (or a call's frame) cannot change it.
    fn kept(&mut self, src: Vec<Operand>, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let mut out = Vec::new();
        for s in src {
            if matches!(s, Operand::Imm { .. } | Operand::Tmp { .. }) {
                out.push(s);
                continue;
            }
            let t = self.temp_of(s.ty(), o)?;
            self.op(
                o,
                Op::Copy {
                    dst: t.clone(),
                    src: s,
                },
            );
            out.push(t);
        }
        Ok(out)
    }

    fn copy_leaves(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        dst: Vec<Operand>,
        src: Vec<Operand>,
    ) -> Result<(), LowerError> {
        // A value whose leaves hold a wide text's run cannot fit a place
        // laid out narrower: refuse it rather than cut it (review rv226 F9,
        // rv230 F1).
        if src.len() > dst.len() {
            return Err(self.unsupported(crate::composite::NARROW_TEXT, o));
        }
        if dst.len() != src.len() {
            // A wide text place takes a narrow value's head, as a constant
            // index's store does (question 996 (a); parts.rs ▸
            // assign_parts).
            if place.ty == ast::Type::Text && self.wide_text_place(place) {
                for (d, s) in dst.into_iter().zip(src) {
                    if d != s {
                        self.op(o, Op::Copy { dst: d, src: s });
                    }
                }
                return Ok(());
            }
            return Err(LowerError::Internal(format!(
                "a copy of {} leaves into {}",
                src.len(),
                dst.len()
            )));
        }
        for (d, s) in dst.into_iter().zip(src) {
            if d != s {
                self.op(o, Op::Copy { dst: d, src: s });
            }
        }
        Ok(())
    }
}
