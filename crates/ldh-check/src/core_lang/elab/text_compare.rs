//! D-TEXT-EQUALITY (rulings ▸ Ninety-second round 3, question 598 (c);
//! 04 §6 Revision 250; 08 Revision 240): `==` and `!=` on a `text`, and
//! on a record or array holding one at any depth, are refused, as
//! D-UNION-EQUALITY refuses a union, since no part says whether two texts
//! compare by the glyphs shown or by the stored template. An optional
//! text beside `none` is its presence test and compares no text. The
//! record and array searches are compare_barrier.rs's.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Type};

use super::operands::At;
use super::{Elab, Reported, Val};

/// Where the values compared hold a text.
pub(super) enum TextHeld {
    /// The values are texts, or optional texts.
    Value,
    /// Arrays whose elements are texts.
    Elements,
    /// A record, the values or their elements, holds a text in the field
    /// at `path`.
    Field {
        record: String,
        path: String,
        elements: bool,
    },
}

/// Whether `t` is a `text`, or an optional one.
pub(super) fn text_or_optional(t: &Type) -> bool {
    match t {
        Type::Optional(inner) => **inner == Type::Text,
        t => *t == Type::Text,
    }
}

/// Whether either side is `none`, whose comparison is a presence test.
pub(super) fn beside_none(l: &Typed, r: &Typed) -> bool {
    matches!(l.kind, TKind::None) || matches!(r.kind, TKind::None)
}

impl Elab<'_, '_> {
    /// D-TEXT-EQUALITY at `at` for a text `held` in the values compared:
    /// the comparison's value, a `bool` whatever failed inside it, as
    /// union_compare.rs gives D-UNION-EQUALITY's.
    pub(super) fn text_compared(&mut self, at: &At, held: TextHeld) -> Val {
        let expr = self.text(at.whole);
        let op = at.text.as_str();
        let d = match held {
            TextHeld::Value => self.catalog(Code::TextEquality, at.whole, &[("expr", expr), ("op", op)]),
            TextHeld::Elements => self
                .catalog(Code::TextEquality, at.whole, &[("expr", expr), ("op", op)])
                .with_remedy(
                    "compare the elements one by one in a for loop, each by what its text stands for",
                ),
            TextHeld::Field {
                record,
                path,
                elements,
            } => {
                let d = self.catalog_also(
                    Code::TextEquality,
                    at.whole,
                    &[
                        ("expr", expr),
                        ("record", &record),
                        ("field", &path),
                        ("op", op),
                    ],
                );
                d.with_remedy(if elements {
                    format!(
                        "compare the elements one by one in a for loop, and in each the fields \
                         other than {path} with {op}"
                    )
                } else {
                    format!("compare the other fields one by one with {op}, leaving out {path}")
                })
            }
        };
        self.report_moved(vec![d]);
        Val::Typed(self.error_expr_of(at.whole, Type::BOOL, Reported::issued()))
    }
}
