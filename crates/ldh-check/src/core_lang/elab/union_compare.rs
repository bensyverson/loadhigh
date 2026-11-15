//! D-UNION-EQUALITY and a payload variant written bare, moved from the walk
//! over the CST (union_eq.rs, variant_args.rs ▸ bare_variant_value;
//! question 428 (c); design part 12 ▸ Where the checks no judge owns
//! live), with the walk's wording.
//!
//! `==` and `!=` on a union are refused; a union is tested with `is` and
//! `match` (03 ▸ Records; rulings ▸ Twelfth round 2, Fortieth round 2).
//! A union on either side is enough, the other side's type unknown too
//! (`r.pop() == Act.Move`); two sides of different known types are the
//! judge's D-TYPE-MISMATCH instead. The remedy writes the `is` test the
//! comparison meant, of the side that is not the variant.
//!
//! A variant that needs a payload written bare as a value is D-ARG-COUNT
//! (rulings ▸ Fortieth round 8), as `.Move()` would be, except as a side of
//! `==` or `!=`, where D-UNION-EQUALITY is its one error (08 ▸
//! D-UNION-EQUALITY Revision 37): there it is typed as its union so that
//! the comparison is refused for what it is.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type, VariantIx};
use ldh_syntax::ast::{BinOp as SOp, LitKind};

use super::super::resolve::Res;
use super::super::tree::{Callee, Expr, ExprKind};
use super::operands::At;
use super::{Elab, Reported, Val};
use crate::symbols::Def;
use crate::ty::Ty;

/// What a side of a comparison is, as the walk typed it.
enum Side {
    /// Of a union (`Choice` included).
    Union(Type),
    /// Of a known type that is no union.
    Other,
    Unknown,
}

impl<'a> Elab<'a, '_> {
    /// Marks the sides of `==` or `!=` at `at` as compared, so a payload
    /// variant written bare there is no D-ARG-COUNT.
    pub(super) fn note_compared(&mut self, at: &At, l: &Expr<'a>, r: &Expr<'a>) {
        if at.equality() {
            self.payload_quiet.insert(l.origin);
            self.payload_quiet.insert(r.origin);
        }
    }

    /// Payload variant `ix` of union `ty` written bare at `origin`:
    /// D-ARG-COUNT naming the payload's fields that have no default; as a
    /// side of `==` or `!=`, or a cell of a column D-TABLE-PAYLOAD-UNION
    /// refuses, a value of the union, which that error refuses.
    pub(super) fn bare_payload_variant(&mut self, origin: Origin, ty: &Type, ix: VariantIx) -> Val {
        if self.payload_quiet.contains(&origin) {
            return Val::Typed(Typed {
                ty: ty.clone(),
                origin,
                kind: TKind::Variant {
                    variant: ix,
                    payload: Vec::new(),
                },
            });
        }
        let union = self.decls.name(ty);
        let syms = self.rules(origin).syms;
        let fields = syms
            .unions
            .get(union.as_str())
            .and_then(|vs| vs.get(ix.0 as usize))
            .map(|v| (v.name, v.fields.clone()));
        let Some((name, fields)) = fields else {
            let why = self.defect(
                origin,
                format!("variant {} of {union}, which it lacks", ix.0),
            );
            return Val::unknown(origin, why);
        };
        let callee = format!("{union}.{name}");
        let span = self.span(origin.file.0, origin.span);
        match crate::payload_rules::count_over(span, &callee, &fields, &[]) {
            Some(d) => {
                self.report_moved(vec![d]);
                Val::unknown(origin, Reported::issued())
            }
            None => {
                let why = self.defect(
                    origin,
                    format!("a payload variant {callee} with every field defaulted"),
                );
                Val::unknown(origin, why)
            }
        }
    }

    /// D-UNION-EQUALITY at `at`, `l == r` or `l != r`, typed `lv` and
    /// `rv`, where either side is of a union and the other of the same
    /// union or unknown: the comparison's value, Unknown. None for any
    /// other comparison, which the judge types.
    pub(super) fn union_compared(
        &mut self,
        at: &At,
        (l, lv): (&Expr<'a>, &Val),
        (r, rv): (&Expr<'a>, &Val),
    ) -> Option<Val> {
        if !at.equality() || is_none(l) || is_none(r) {
            return None;
        }
        // A variant on the left reads as its twin on the right: the other
        // side is the subject the `is` test reads.
        let ((subject, sv), (other, ov)) = if self.variant_form(l) {
            ((r, rv), (l, lv))
        } else {
            ((l, lv), (r, rv))
        };
        let u = match (self.side(subject, sv, ov), self.side(other, ov, sv)) {
            (Side::Union(a), Side::Union(b)) if self.decls.old(&a) == self.decls.old(&b) => a,
            (Side::Union(u), Side::Unknown) | (Side::Unknown, Side::Union(u)) => u,
            _ => return None,
        };
        let d = self.union_equality_diag(at, subject, other, &u);
        self.report_moved(vec![d]);
        // A comparison is a `bool` whatever failed inside it, as the walk
        // typed it: `if let b = g == .Idle` is still D-NEVER-NONE (review
        // rv85 F4).
        let e = self.error_expr_of(at.whole, Type::BOOL, Reported::issued());
        Some(Val::Typed(e))
    }

    /// D-UNION-EQUALITY's second wording at `at`, `l == r` or `l != r`,
    /// both sides typed as one record (optional through a chain) that
    /// holds a union in a field, a nested record's or an array or ring
    /// field's elements (review rv99 F1, rv101 F3; 03 ▸ Records: a record
    /// compares when every field is comparable): the comparison's value, as
    /// [`Self::union_compared`] gives it. None for any other comparison.
    pub(super) fn record_union_compared(&mut self, at: &At, lv: &Val, rv: &Val) -> Option<Val> {
        let (Val::Typed(l), Val::Typed(r)) = (lv, rv) else {
            return None;
        };
        let record = |t: &Type| match self.decls.old(t) {
            Ty::Optional(inner) => *inner,
            t => t,
        };
        let (Ty::Record(name), right) = (record(&l.ty), record(&r.ty)) else {
            return None;
        };
        if !at.equality() || right != Ty::Record(name.clone()) {
            return None;
        }
        let (field, union) = held_union(self.decls.syms, &name)?;
        let d = self
            .catalog_also(
                Code::UnionEquality,
                at.whole,
                &[
                    ("expr", self.text(at.whole)),
                    ("record", &name),
                    ("field", &field),
                    ("ty", &union),
                    ("op", &at.text),
                    // The code's remedy, which needs these, is replaced.
                    ("test", ""),
                    ("subject", ""),
                ],
            )
            .with_remedy(format!(
                "compare the fields one by one: {field} with is or match, the others with {}",
                at.text
            ));
        self.report_moved(vec![d]);
        let e = self.error_expr_of(at.whole, Type::BOOL, Reported::issued());
        Some(Val::Typed(e))
    }

    /// The walk's D-UNION-EQUALITY at `at` comparing `subject`, the side
    /// the `is` test reads, with `other`, which may name the variant, a
    /// union `u`.
    fn union_equality_diag(
        &self,
        at: &At,
        subject: &Expr<'a>,
        other: &Expr<'a>,
        u: &Type,
    ) -> Diagnostic {
        let name = self.decls.name(u);
        // As written, with its parentheses, which an `if` needs before `is`
        // (review rv85 F5).
        let subject_text = self.text(self.parenthesized_origin(subject.origin));
        let variant = self.variant_named(other, u);
        let is_test = format!("{subject_text} is .{}", variant.unwrap_or("Variant"));
        let test = if at.op == SOp::Ne {
            format!("!({is_test})")
        } else {
            is_test
        };
        let d = self.catalog(
            Code::UnionEquality,
            at.whole,
            &[
                ("expr", self.text(at.whole)),
                ("ty", &name),
                ("op", &at.text),
                ("test", &test),
                ("subject", subject_text),
            ],
        );
        // Two variants written out leave no value to test; a union with no
        // payload has nothing for a match to read.
        let payload = self.has_payload(u);
        if self.variant_form(subject) {
            d.with_remedy(format!("test a value of {name} with is, or match on it"))
        } else if payload {
            d
        } else {
            d.with_remedy(format!("write {test}, or match on {subject_text}"))
        }
    }

    /// Whether some variant of union `u` has a payload.
    pub(super) fn has_payload(&self, u: &Type) -> bool {
        self.decls
            .variant_names(u)
            .iter()
            .any(|v| self.decls.variant(u, v).is_some_and(|(_, f)| !f.is_empty()))
    }

    /// What side `e`, typed `v` beside its partner typed `partner`, is: a
    /// variant the elaborator refused (`Act.Nope`) is of its union still,
    /// `.V` of its partner's, as the walk typed it.
    fn side(&self, e: &Expr<'a>, v: &Val, partner: &Val) -> Side {
        // A ring's `pop()` is an optional union, compared all the same.
        let union = |t: &Type| match (self.decls.old(t), t) {
            (Ty::Union(_), _) => Side::Union(t.clone()),
            (Ty::Optional(i), Type::Optional(inner)) if matches!(*i, Ty::Union(_)) => {
                Side::Union((**inner).clone())
            }
            (Ty::Unknown, _) => Side::Unknown,
            _ => Side::Other,
        };
        match v {
            Val::Typed(t) => union(&t.ty),
            Val::Unknown { .. } => match (self.qualifier(e), partner) {
                (Some(q), _) => union(&q),
                (None, Val::Typed(p)) if self.variant_form(e) => union(&p.ty),
                _ => Side::Unknown,
            },
            _ => Side::Other,
        }
    }

    /// Whether `e` is a variant or member written as a value: `.V`,
    /// `.V(…)`, `Q.V` or `Q.V(…)` for a union `Q`.
    fn variant_form(&self, e: &Expr<'a>) -> bool {
        match &e.kind {
            ExprKind::Member(_) => true,
            ExprKind::Field(..) => self.qualifier(e).is_some(),
            ExprKind::Call(c) => match &c.callee {
                Callee::Expr(f) => self.variant_form(f),
                Callee::Place(_) => false,
            },
            _ => false,
        }
    }

    /// The union `Q` that qualifies `e`, `Q.V` or `Q.V(…)`, where `Q`
    /// names a union.
    fn qualifier(&self, e: &Expr<'a>) -> Option<Type> {
        match &e.kind {
            ExprKind::Field(base, _) => {
                let ExprKind::Name(q) = base.kind else {
                    return None;
                };
                if self.names.by_origin.get(&base.origin) != Some(&Res::Item(Def::Union)) {
                    return None;
                }
                Some(match q {
                    "Choice" => Type::Choice,
                    q => Type::Union(ldh_ir::ast::UnionId(self.decls.unions.id(q)?)),
                })
            }
            ExprKind::Call(c) => match &c.callee {
                Callee::Expr(f) => self.qualifier(f),
                Callee::Place(_) => None,
            },
            _ => None,
        }
    }

    /// The variant of union `u` that `e` names, when it is `.V`, `Q.V` or
    /// either with a payload, and `u` has it; or a bare name that spells a
    /// variant of `u` in any case, as `c == back` means `.Back` (04 ▸
    /// Menus; review rv14 L2).
    fn variant_named(&self, e: &Expr<'a>, u: &Type) -> Option<&'a str> {
        let names = self.decls.variant_names(u);
        let spelled = |text: &str| names.iter().copied().find(|v| v.eq_ignore_ascii_case(text));
        match &e.kind {
            ExprKind::Name(n) => spelled(n),
            // `back` is a literal word, never a name.
            ExprKind::Lit(LitKind::Back, text) => spelled(text),
            ExprKind::Member(Some(m)) => names.iter().copied().find(|v| *v == m.text),
            ExprKind::Field(_, m) => {
                let q = self.qualifier(e)?;
                if self.decls.old(&q) != self.decls.old(u) {
                    return None;
                }
                names.iter().copied().find(|v| *v == m.text)
            }
            ExprKind::Call(c) => match &c.callee {
                Callee::Expr(f) => self.variant_named(f, u),
                Callee::Place(_) => None,
            },
            _ => None,
        }
    }
}

/// Where a value of some type holds a union.
pub(super) enum Held {
    /// The value, or its arrays' and rings' elements, are of union `0`.
    Elements(String),
    /// Record `record`, the value or its elements, holds union `union` in
    /// the field at `path` (`i.m`).
    Field {
        record: String,
        path: String,
        union: String,
    },
}

/// Where a value of type `t` holds a union: itself or its arrays' and
/// rings' elements, or a field of the record they are ([`held_union`]).
pub(super) fn union_within(syms: &crate::symbols::Symbols<'_>, t: &Ty) -> Option<Held> {
    match elements(t) {
        Ty::Union(u) => Some(Held::Elements(u.clone())),
        Ty::Record(r) => held_union(syms, r).map(|(path, union)| Held::Field {
            record: r.clone(),
            path,
            union,
        }),
        _ => None,
    }
}

/// `t`'s elements, through every array and ring around them.
fn elements(mut t: &Ty) -> &Ty {
    while let Ty::Array(inner, _) | Ty::Ring(inner, _) = t {
        t = inner;
    }
    t
}

/// The first field of record `name`, in declaration order and depth
/// first, that holds a union, itself, in a nested record's field (`i.m`)
/// or as an array's or a ring's elements: its path and the union's name.
/// An actor reference is never followed, and a record already searched is
/// not searched again, which stops one that holds itself (its declaration
/// refuses it). A worklist, not a recursion, so a chain of records as deep
/// as a program may write cannot exhaust the stack (review rv101 F1).
fn held_union(syms: &crate::symbols::Symbols<'_>, name: &str) -> Option<(String, String)> {
    let fields = |r: &str| syms.records.get(r).map_or(&[][..], Vec::as_slice);
    let mut seen = std::collections::HashSet::from([name]);
    // Each record being searched, outermost first, with its next field.
    let mut stack: Vec<(&str, usize)> = vec![(name, 0)];
    while let Some(&(record, i)) = stack.last() {
        let Some(f) = fields(record).get(i) else {
            stack.pop();
            continue;
        };
        stack.last_mut().expect("a record being searched").1 += 1;
        match elements(&f.ty) {
            Ty::Union(u) => {
                let path: Vec<&str> = stack.iter().map(|&(r, n)| fields(r)[n - 1].name).collect();
                return Some((path.join("."), u.clone()));
            }
            Ty::Record(r) if seen.insert(r.as_str()) => stack.push((r.as_str(), 0)),
            _ => {}
        }
    }
    None
}

/// Whether `e` is `none`, whose comparison with a union is
/// none_operand's one D-TYPE-MISMATCH (review rv63 F4).
fn is_none(e: &Expr<'_>) -> bool {
    matches!(e.kind, ExprKind::Lit(LitKind::None, _))
}
