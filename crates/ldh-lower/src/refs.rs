//! Stored references to actors (question 710 (a), rulings ▸ Ninety-sixth
//! round 6; patterns.md Errata 61). In a program where an actor can end
//! while its scene runs (ends.rs ▸ actors_end), a reference kept in a
//! place (a `var`, a scene or actor field, a ring item, a frame, a record
//! in any of them) is its slot's address and the slot's generation as it
//! was when the reference was made, three bytes; phase 5 bumps the slot's
//! generation when it frees it (patterns.md §8, ldh-gb lifecycle.rs), so
//! a reference whose generation differs reads `none`, as the interpreter's
//! does (ldh-interp memory.rs ▸ resolve). A reference as a value (a
//! temporary, an actor parameter's pointer, a `for` item) is the address
//! alone, of an actor live now: storing one copies its slot's generation
//! beside it, a copy between places moves all three bytes, and every
//! test of a stored one compares its generation with its slot's first,
//! then finds the slot occupied. A spawn into a full `recycle` pool frees
//! a slot mid-tick, so a program with one keeps every reference that can
//! outlive a statement with its generation (recycle_refs.rs; Errata 116).
//! Elsewhere a reference is the address alone, as before.

use ldh_ir::ast::{self, BinaryOp, ExprKind, Origin};
use ldh_ir::lir::{BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::{BinOp, Scalar};

use crate::LowerError;
use crate::code::Lower;

/// How the program keeps a stored reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefForm {
    /// Its slot's address alone: no actor can end while its scene runs, so
    /// no stored reference outlives its actor in its scene; or no place
    /// that outlives a tick holds one (ends.rs ▸ stores_ref) and no spawn
    /// frees a slot within the tick (recycle_refs.rs).
    Address,
    /// Its slot's address, then the slot's generation it saw.
    Checked,
}

impl RefForm {
    pub(crate) fn of(m: &crate::model::Model<'_>) -> RefForm {
        let held = crate::ends::stores_ref(m.p) || crate::recycle_refs::replaces_mid_tick(m.p);
        if crate::ends::actors_end(m) && held {
            RefForm::Checked
        } else {
            RefForm::Address
        }
    }
}

/// The slot's generation byte (patterns.md §8: `+1 gen`).
pub(crate) const SLOT_GEN: u16 = 1;

/// The slot's kind byte, 0 while it is free (patterns.md §8: `+0`).
const SLOT_KIND: u16 = 0;

/// The program word a reference's address goes through when the place
/// holding it is not at a fixed address (`rarg` reads through a pointer
/// at one).
pub(crate) const REF_AT: &str = "wRefAt";

/// Whether `t` is a reference to an actor: a kind or protocol, or an
/// optional one.
pub(crate) fn is_ref(t: &ast::Type) -> bool {
    match t {
        ast::Type::Kind(_) | ast::Type::Protocol(_) => true,
        ast::Type::Optional(inner) => {
            matches!(**inner, ast::Type::Kind(_) | ast::Type::Protocol(_))
        }
        _ => false,
    }
}

/// `a == b` or `a != b` of references: whether it is `==`, and its sides.
pub(crate) fn ref_equality(e: &ast::Expr) -> Option<(bool, &ast::Expr, &ast::Expr)> {
    match &e.kind {
        ExprKind::Binary {
            op: BinaryOp::Arith(op @ (BinOp::Eq | BinOp::Ne)),
            lhs,
            rhs,
            ..
        } if is_ref(&lhs.ty) || is_ref(&rhs.ty) => Some((*op == BinOp::Eq, lhs, rhs)),
        _ => None,
    }
}

/// A reference as the lowering finds it.
#[derive(Clone)]
pub(crate) enum Held {
    /// A stored one's address and generation: `none` where the address
    /// is 0 or the generation is not its slot's.
    Place { addr: Operand, generation: Operand },
    /// An address, 0 for `none`, naming an actor live now.
    Value(Operand),
}

impl Held {
    /// A place's leaves as a reference: two in the checked form, one
    /// (the address) otherwise.
    pub(crate) fn of_leaves(parts: &[Operand]) -> Result<Held, LowerError> {
        match parts {
            [v] => Ok(Held::Value(v.clone())),
            [addr, generation] => Ok(Held::Place {
                addr: addr.clone(),
                generation: generation.clone(),
            }),
            _ => Err(LowerError::Internal(format!(
                "a reference of {} leaves",
                parts.len()
            ))),
        }
    }
}

/// Where [`Lower::held`] leaves a `fn` call's reference.
#[derive(Clone, Copy)]
enum CallValue {
    /// In the callee's `ret` slot, for a consumer that reads it before
    /// any other call (a test).
    InRet,
    /// Copied into temporaries.
    Copied,
}

fn zero(ty: Scalar) -> Operand {
    Operand::Imm { value: 0, ty }
}

impl Lower<'_> {
    /// Whether a value of type `t` is a reference kept as its address and
    /// generation.
    pub(crate) fn checked_ref(&self, t: &ast::Type) -> bool {
        self.m.refs == RefForm::Checked && is_ref(t)
    }

    /// Whether `e` is `==` or `!=` of references in the checked form.
    pub(crate) fn checked_compare(&self, e: &ast::Expr) -> bool {
        self.m.refs == RefForm::Checked && ref_equality(e).is_some()
    }

    fn ref_at(&self, o: &Origin) -> Result<u16, LowerError> {
        self.statics
            .words
            .iter()
            .find(|w| w.name == REF_AT)
            .map(|w| w.address)
            .ok_or_else(|| {
                LowerError::Internal(format!("{}: no {REF_AT} for a reference", self.m.at(o)))
            })
    }

    /// `e`, a reference, as the lowering finds it; a call's value read in
    /// its `ret` slot, so valid only until the next call (a test's).
    pub(crate) fn held(&mut self, e: &ast::Expr) -> Result<Held, LowerError> {
        self.held_as(e, CallValue::InRet)
    }

    fn held_as(&mut self, e: &ast::Expr, call: CallValue) -> Result<Held, LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::None => return Ok(Held::Value(zero(Scalar::U16))),
            ExprKind::Default(d) => {
                let d = crate::composite::default_of(self.m.p, d)
                    .ok_or_else(|| self.unsupported("this left-out argument", o))?;
                return self.held_as(d, call);
            }
            ExprKind::Convert { value, .. } if is_ref(&value.ty) => {
                return self.held_as(value, call);
            }
            _ => {}
        }
        // A `for` item is the base (patterns.md Errata 39): its address
        // through the scratch word, its generation at the base.
        if self.item_ref(e) {
            let at = self.ref_at(o)?;
            self.op(
                o,
                Op::Addr {
                    dst: at,
                    of: Operand::Base {
                        offset: 0,
                        ty: Scalar::U8,
                    },
                },
            );
            let addr = self.temp_of(Scalar::U16, o)?;
            self.op(
                o,
                Op::Copy {
                    dst: addr.clone(),
                    src: Operand::Abs {
                        address: at,
                        ty: Scalar::U16,
                    },
                },
            );
            // Its generation as its iteration began where the body can
            // replace it (recycle_refs.rs), else its slot's now.
            let generation = self.item_gen.clone().unwrap_or(Operand::Base {
                offset: SLOT_GEN,
                ty: Scalar::U8,
            });
            return Ok(Held::Place { addr, generation });
        }
        let parts = match &e.kind {
            ExprKind::Name(n) => self.name_parts(n, &e.ty, o)?,
            ExprKind::Field { base, field } => self.field_parts(base, *field, o)?,
            _ if crate::calls::user_call(e).is_some() => {
                let c = crate::calls::user_call(e).expect("a call");
                match call {
                    CallValue::InRet => self.call_ret(o, c)?,
                    CallValue::Copied => self.call_parts(o, c)?,
                }
            }
            _ => return Ok(Held::Value(self.expr(e)?)),
        };
        Held::of_leaves(&parts)
    }

    /// `e`, a reference of the checked form, as a place's two leaves: a
    /// stored one's own, or a live one's address and its slot's
    /// generation now. A call's are copied out of its `ret` slot, since
    /// the consumer may evaluate other values, calling the same `fn`
    /// again, before it stores these (a record's fields, a call's or a
    /// spawn's arguments; review rv137 F1, as rv124 F1 for other values).
    pub(crate) fn ref_parts(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        Ok(match self.held_as(e, CallValue::Copied)? {
            Held::Place { addr, generation } => vec![addr, generation],
            Held::Value(v) => {
                let generation = self.stamp(&v, &e.origin)?;
                vec![v, generation]
            }
        })
    }

    /// The generation of the slot the live reference `v` names, into a
    /// temporary; any byte for `none`, whose address 0 decides alone.
    fn stamp(&mut self, v: &Operand, o: &Origin) -> Result<Operand, LowerError> {
        if let Operand::Imm { .. } = v {
            return Ok(zero(Scalar::U8));
        }
        let ptr = self.ref_ptr(v, o)?;
        let generation = self.temp_of(Scalar::U8, o)?;
        self.op(
            o,
            Op::Copy {
                dst: generation.clone(),
                src: Operand::Ind {
                    ptr,
                    offset: SLOT_GEN,
                    ty: Scalar::U8,
                },
            },
        );
        Ok(generation)
    }

    /// A fixed address whose two bytes hold `addr`, for `rarg`: its own
    /// place's, or the scratch word's once `addr` is copied there. A null
    /// address reads ROM's byte 1 through it, which nothing then uses.
    pub(crate) fn ref_ptr(&mut self, addr: &Operand, o: &Origin) -> Result<u16, LowerError> {
        if let Operand::Abs { address, .. } = addr {
            return Ok(*address);
        }
        let at = self.ref_at(o)?;
        self.op(
            o,
            Op::Copy {
                dst: Operand::Abs {
                    address: at,
                    ty: Scalar::U16,
                },
                src: addr.clone(),
            },
        );
        Ok(at)
    }

    /// Ends the block in a branch to `t` when the reference `h` names an
    /// actor (it is not `none`), else to `f`.
    pub(crate) fn live_branch(
        &mut self,
        h: Held,
        o: &Origin,
        t: BlockId,
        f: BlockId,
    ) -> Result<(), LowerError> {
        match h {
            Held::Value(Operand::Imm { value, .. }) => {
                self.finish(o, Term::Goto(if value != 0 { t } else { f }));
            }
            Held::Value(v) => self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Ne,
                        a: v,
                        b: zero(Scalar::U16),
                    },
                    then: t,
                    otherwise: f,
                },
            ),
            Held::Place { addr, generation } => {
                let mid = self.new_block(o);
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Ne,
                            a: addr.clone(),
                            b: zero(Scalar::U16),
                        },
                        then: mid,
                        otherwise: f,
                    },
                );
                self.enter(mid);
                let ptr = self.ref_ptr(&addr, o)?;
                let occupied = self.new_block(o);
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Eq,
                            a: Operand::Ind {
                                ptr,
                                offset: SLOT_GEN,
                                ty: Scalar::U8,
                            },
                            b: generation,
                        },
                        then: occupied,
                        otherwise: f,
                    },
                );
                // A free slot reads `none` whatever its generation: after a
                // multiple of 256 frees the byte has come round to the one
                // the reference saw, where the interpreter's count has not
                // (ldh-interp memory.rs ▸ resolve; review rv137 F2).
                self.enter(occupied);
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Ne,
                            a: Operand::Ind {
                                ptr,
                                offset: SLOT_KIND,
                                ty: Scalar::U8,
                            },
                            b: zero(Scalar::U8),
                        },
                        then: t,
                        otherwise: f,
                    },
                );
            }
        }
        Ok(())
    }

    /// `e`, a reference, as an address: 0 where it reads `none`.
    pub(crate) fn ref_value(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        let h = self.held(e)?;
        self.held_value(h, &e.origin)
    }

    /// The reference `h` as an address: 0 where it reads `none`.
    pub(crate) fn held_value(&mut self, h: Held, o: &Origin) -> Result<Operand, LowerError> {
        let Held::Place { addr, .. } = &h else {
            let Held::Value(v) = h else { unreachable!() };
            return Ok(v);
        };
        let addr = addr.clone();
        let v = self.temp_of(Scalar::U16, o)?;
        let (live, dead, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
        self.live_branch(h, o, live, dead)?;
        for (b, src) in [(live, addr), (dead, zero(Scalar::U16))] {
            self.enter(b);
            self.op(
                o,
                Op::Copy {
                    dst: v.clone(),
                    src,
                },
            );
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
        Ok(v)
    }

    /// Ends the block in a branch on `e`, `==` or `!=` of references in
    /// the checked form ([`ref_equality`]): against `none`, a test of the
    /// other side; of two references, what each reads compared, as the
    /// interpreter compares them (ldh-interp arith.rs).
    pub(crate) fn ref_branch(
        &mut self,
        e: &ast::Expr,
        t: BlockId,
        f: BlockId,
    ) -> Result<(), LowerError> {
        let o = &e.origin;
        let Some((eq, lhs, rhs)) = ref_equality(e) else {
            return Err(LowerError::Internal("no reference compare".into()));
        };
        let (same, differ) = if eq { (t, f) } else { (f, t) };
        match (&lhs.kind, &rhs.kind) {
            (_, ExprKind::None) => {
                let h = self.held(lhs)?;
                self.live_branch(h, o, differ, same)
            }
            (ExprKind::None, _) => {
                let h = self.held(rhs)?;
                self.live_branch(h, o, differ, same)
            }
            _ => {
                let a = self.ref_value(lhs)?;
                let b = self.ref_value(rhs)?;
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Eq,
                            a,
                            b,
                        },
                        then: same,
                        otherwise: differ,
                    },
                );
                Ok(())
            }
        }
    }
}
