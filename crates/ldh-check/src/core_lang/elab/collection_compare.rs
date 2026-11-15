//! `==` and `!=` on two arrays or two rings (leaf `LpVVNJ`): 04 §6 gives
//! them no row, so "a pair with no row is an error", D-TYPE-MISMATCH at the
//! left operand with an element-wise loop as the remedy, or, where a union
//! is inside two of one type, D-UNION-EQUALITY, that loop's comparisons being
//! refused too (question 547 asks whether arrays should compare). An
//! array inside a record still compares, element by element, as the
//! record's fields do (03 ▸ Records, Revision 184).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Type};

use super::operands::At;
use super::union_compare::{Held, union_within};
use super::{Elab, Reported, Val};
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
    /// The refusal of `l == r` or `l != r` at `at`, both sides arrays or
    /// rings: the comparison's value.
    pub(super) fn collection_compared(&mut self, at: &At, l: &Typed, r: &Typed) -> Val {
        let old = |t: &Type| match self.decls.old(t) {
            Ty::Optional(inner) => *inner,
            t => t,
        };
        let (lt, rt) = (old(&l.ty), old(&r.ty));
        // Of two types, the pair is the fault, as a union beside another
        // type is D-TYPE-MISMATCH.
        let held = (lt == rt)
            .then(|| union_within(self.decls.syms, &lt))
            .flatten();
        if let Some(held) = held {
            self.union_inside(at, held);
            return Val::Typed(self.error_expr_of(at.whole, Type::BOOL, Reported::issued()));
        }
        let op = &at.text;
        let (want, remedy) = match lt {
            Ty::Ring(..) => (
                "a value, not a ring,",
                format!("{op} takes no ring: compare the elements one by one in a for loop"),
            ),
            _ => (
                "a value, not an array,",
                format!(
                    "{op} takes no array: compare the elements one by one, {}[i] == {}[i] in a \
                     for loop",
                    self.text(l.origin),
                    self.text(r.origin)
                ),
            ),
        };
        let got = self.decls.name(&l.ty);
        let why = self.operand_mismatch(at, l, want, &got, remedy);
        Val::unknown(at.whole, why)
    }

    /// D-UNION-EQUALITY at `at` for a union `held` inside the arrays or
    /// rings compared: the union's wording for elements of a union, the
    /// record's for elements of a record holding one.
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
