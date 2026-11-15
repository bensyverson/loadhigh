//! `==` and `!=` on two arrays or two rings (04 §6 Revision 204; rulings ▸
//! Eighty-eighth round 16, question 547): two arrays of one type compare
//! element by element, as an array field of a record does (03 ▸ Records,
//! Revision 184). Elements that hold a union are D-UNION-EQUALITY, those
//! loops' comparisons being refused too; elements that hold a text are
//! D-TEXT-EQUALITY (rulings ▸ Ninety-second round 3); two rings, and arrays whose
//! elements are rings or records holding one, have no row, D-TYPE-MISMATCH
//! with an element-wise loop as the remedy; arrays of two types are the
//! pair's D-TYPE-MISMATCH, as any two types are.

use ldh_diag::Code;
use ldh_ir::ast::{Conversion, Expr as Typed, Operands, Type};

use super::compare_barrier::Within;
use super::fit::convert;
use super::operands::At;
use super::operands_pair::{binary_op, node};
use super::report::{Expected, Shape};
use super::text_compare::{TextHeld, beside_none};
use super::{Elab, Reported, Site, Val, Work};
use crate::ty::Ty;

/// Whether `t`, or the value of optional `t`, is an array or a ring.
pub(super) fn collection(t: &Type) -> bool {
    let t = match t {
        Type::Optional(inner) => inner,
        t => t,
    };
    matches!(t, Type::Array(..) | Type::Ring(..))
}

impl Elab<'_, '_> {
    /// `l == r` or `l != r` at `at`, both sides arrays or rings: the
    /// comparison, or its refusal.
    pub(super) fn collection_compared(&mut self, at: &At, l: Typed, r: Typed) -> Val {
        let old = |t: &Type| match self.decls.old(t) {
            Ty::Optional(inner) => *inner,
            t => t,
        };
        let (lt, rt) = (old(&l.ty), old(&r.ty));
        // Of two types, the pair is the fault, as a union beside another
        // type is D-TYPE-MISMATCH.
        if lt != rt {
            let why = self.collections_of_two_types(at, &l, &r);
            return Val::unknown(at.whole, why);
        }
        // Beside `none`, a chain's optional is tested for presence, which
        // compares nothing inside it.
        let barrier = if beside_none(&l, &r) {
            None
        } else {
            self.barrier_within(&lt)
        };
        match barrier {
            Some(Within::Elements(union)) => {
                self.union_inside(at, Held::Elements(union));
                return Val::Typed(self.error_expr_of(at.whole, Type::BOOL, Reported::issued()));
            }
            Some(Within::Union {
                record,
                path,
                union,
            }) => {
                self.union_inside(
                    at,
                    Held::Field {
                        record,
                        path,
                        union,
                    },
                );
                return Val::Typed(self.error_expr_of(at.whole, Type::BOOL, Reported::issued()));
            }
            Some(Within::Texts) => {
                return self.text_compared(at, TextHeld::Elements);
            }
            Some(Within::TextField { record, path }) => {
                let held = TextHeld::Field {
                    record,
                    path,
                    elements: true,
                };
                return self.text_compared(at, held);
            }
            Some(Within::Ring) => {
                let why = self.ring_compared(at, &l, &r, matches!(lt, Ty::Ring(..)));
                return Val::unknown(at.whole, why);
            }
            Some(Within::RingField { path, .. }) => {
                let why = self.ring_field_compared(at, &l, &path);
                return Val::unknown(at.whole, why);
            }
            None => {}
        }
        // One optional through a chain beside its value: the value becomes
        // one, as any equality's does (operands_pair.rs ▸ Equal).
        let (row, l, r) = match (&l.ty, &r.ty) {
            (Type::Optional(_), Type::Optional(_)) | (_, _) if l.ty == r.ty => (l.ty.clone(), l, r),
            (Type::Optional(_), _) => {
                let t = l.ty.clone();
                (t.clone(), l, some(r, t))
            }
            _ => {
                let t = r.ty.clone();
                (t.clone(), some(l, t), r)
            }
        };
        let op = binary_op(at.op);
        Val::Typed(node(at, op, Operands::Equality(row), Type::BOOL, (l, r)))
    }

    /// D-TYPE-MISMATCH at the right side of `at`, arrays or rings of two
    /// types.
    fn collections_of_two_types(&mut self, at: &At, l: &Typed, r: &Typed) -> Reported {
        let want = Expected::Type(&l.ty);
        let got = Work::Known(r.ty.clone());
        let repair = self.repair(want, &got);
        let site = Site::compared(self.text(l.origin), at.misuse());
        self.mismatch(want, &got, r.origin, &site, (repair, Shape::of(&r.kind)))
    }

    /// D-TYPE-MISMATCH at the left side of `at`: two rings (`ring`), or
    /// arrays of rings, which no row compares.
    fn ring_compared(&mut self, at: &At, l: &Typed, r: &Typed, ring: bool) -> Reported {
        let op = &at.text;
        let remedy = if ring {
            format!("{op} takes no ring: compare the elements one by one in a for loop")
        } else {
            format!(
                "{op} takes no ring: compare the elements one by one, each of {}[i] and {}[i] in a \
                 for loop",
                self.text(l.origin),
                self.text(r.origin)
            )
        };
        let got = self.decls.name(&l.ty);
        self.operand_mismatch(at, l, "a value, not a ring,", &got, remedy)
    }

    /// D-TYPE-MISMATCH at the left side of `at`, of a record, or arrays of
    /// one, holding a ring in the field at `path` (review rv103 F1).
    pub(super) fn ring_field_compared(&mut self, at: &At, l: &Typed, path: &str) -> Reported {
        let op = &at.text;
        let remedy = format!(
            "{op} takes no ring: compare the fields one by one, {path}'s elements in a for loop, \
             the others with {op}"
        );
        let got = self.decls.name(&l.ty);
        self.operand_mismatch(at, l, "a value with no ring inside,", &got, remedy)
    }

    /// D-UNION-EQUALITY at `at` for a union `held` inside the arrays
    /// compared: the union's wording for elements of a union, the record's
    /// for elements of a record holding one.
    fn union_inside(&mut self, at: &At, held: Held) {
        let expr = self.text(at.whole);
        let op = at.text.as_str();
        let d = match held {
            Held::Elements(union) => {
                self.catalog(
                    Code::UnionEquality,
                    at.whole,
                    &[
                        ("expr", expr),
                        ("ty", &union),
                        ("op", op),
                        // The code's remedy, which needs these, is replaced.
                        ("test", ""),
                        ("subject", ""),
                    ],
                )
                .with_remedy("compare the elements one by one in a for loop, each with is or match")
            }
            Held::Field {
                record,
                path,
                union,
            } => self
                .catalog_also(
                    Code::UnionEquality,
                    at.whole,
                    &[
                        ("expr", expr),
                        ("record", &record),
                        ("field", &path),
                        ("ty", &union),
                        ("op", op),
                        ("test", ""),
                        ("subject", ""),
                    ],
                )
                .with_remedy(format!(
                    "compare the elements one by one in a for loop, and in each {path} with is or \
                     match, the others with {op}"
                )),
        };
        self.report_moved(vec![d]);
    }
}

/// Where the elements compared hold a union.
enum Held {
    Elements(String),
    Field {
        record: String,
        path: String,
        union: String,
    },
}

/// `e` made a value of optional `t`.
fn some(e: Typed, t: Type) -> Typed {
    convert(e, Conversion::Some, t)
}
