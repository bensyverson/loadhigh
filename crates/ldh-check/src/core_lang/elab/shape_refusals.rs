//! User errors the elaborator refused only as D-CHECKER-GAP until
//! question 439 gave them codes (rulings ▸ Eighty-second round 10; part 12
//! ▸ Where the checks no judge owns live): a tuple pattern of another type,
//! a `for` over a value that is no sequence and a value returned from no
//! result are D-TYPE-MISMATCH with a place of their own; a payload pattern
//! on an enum member or of the wrong count is D-ARG-COUNT worded for
//! patterns; `if let B` of a single kind is D-NEVER-NONE. The walk over
//! the CST judges none of them, so each is the elaborator's alone.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Expr as Typed, Origin, Type};

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// D-TYPE-MISMATCH at the tuple pattern at `at` of `n` parts, written
    /// in a `decl`, against a value of type `ty` that is no vector, or a
    /// vector and a tuple of another count: `expected u8 in a match
    /// pattern, found v2 ((a, b))`.
    #[inline(never)]
    pub(super) fn tuple_pattern_mismatch(
        &mut self,
        ty: &Type,
        n: usize,
        (at, decl): (Origin, &str),
    ) -> Reported {
        if matches!(ty, Type::Error) {
            return self.elsewhere(at, "a tuple pattern of a refused type");
        }
        let got = if n == 2 {
            "v2".to_owned()
        } else {
            format!("a tuple of {n}")
        };
        let written = self.text(at);
        self.pattern_mismatch(ty, &got, written, (at, decl))
    }

    /// D-ARG-COUNT at the pattern at `at` naming `named` payload patterns
    /// for member or variant `name` of `ty`, whose payload is `fields`
    /// (none for an enum member): `Mood.calm takes no payload; this pattern
    /// names 1`, `A.Hit takes 1 field; this pattern names 2`, as a
    /// construction's count is worded.
    #[inline(never)]
    pub(super) fn payload_pattern_count(
        &mut self,
        (ty, name): (&Type, &str),
        named: usize,
        fields: &[(&str, Option<Type>)],
        at: Origin,
    ) -> Reported {
        let owner = self.decls.name(ty);
        let takes = match fields.len() {
            0 => "no payload".to_owned(),
            1 => "1 field".to_owned(),
            n => format!("{n} fields"),
        };
        let message = format!("{owner}.{name} takes {takes}; this pattern names {named}");
        let text = self.text(at);
        let written = text.split('(').next().unwrap_or(text).trim();
        let remedy = if fields.is_empty() {
            format!("write {written}, without parentheses")
        } else {
            // `_` first, which binds nothing, so the remedy never shadows a
            // local named like a field (review rv83b F3), as
            // D-PATTERN-MISSING-PAYLOAD's does.
            let names: Vec<&str> = fields.iter().map(|(f, _)| *f).collect();
            let wild = vec!["_"; fields.len()].join(", ");
            format!(
                "write one pattern per field: {written}({wild}) to ignore the payload, or {written}({}) to bind it",
                names.join(", ")
            )
        };
        let d = Diagnostic::new(Code::ArgCount, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        // No judge owns the code, so it is kept beside the walk's errors,
        // which never report it (owners.rs ▸ merge).
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// D-TYPE-MISMATCH at `source`, a `for` loop's sequence typed as no
    /// array, pool, ring, table, protocol or range: `expected an array, a
    /// pool or a range in for, found bool (b)`. A refused type is that
    /// refusal's (`at`, the loop).
    #[inline(never)]
    pub(super) fn no_sequence(&mut self, source: &Typed, at: Origin) -> Reported {
        if matches!(source.ty, Type::Error | Type::Unit) {
            return self.elsewhere(at, "a for loop over a value that is no sequence");
        }
        let got = self.decls.name(&source.ty);
        let expr = self.text(source.origin);
        let d = self
            .catalog(
                Code::TypeMismatch,
                source.origin,
                &[
                    ("want", "an array, a pool or a range"),
                    ("place", "for"),
                    ("got", &got),
                    ("expr", expr),
                ],
            )
            .with_remedy("loop over a range (for i in 0..n), an array or a pool");
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `e`, a value returned from the item being
    /// elaborated, which has no result (a `proc`, `task` or `fn` that
    /// declares none, a script, a handler, a test): `expected no value in
    /// return of proc p, found u8 (3)`. A value with no type of its own is
    /// that value's refusal (`at`, the `return`).
    #[inline(never)]
    pub(super) fn returned_from_no_result(&mut self, e: &Expr<'a>, at: Origin) -> Reported {
        // A value that takes its type from its place (`.Stop`, `none`,
        // `(1, 2)`) has none here: its own refusal, D-ANNOTATION-NEEDED,
        // named a fix the return still refuses (review rv83b F4).
        let (got, ty) = match contextual(e) {
            Some(got) => (got, None),
            None => {
                let v = self.synth(e);
                let v = self.settle(v);
                let ty = match v {
                    super::Val::Typed(t) if !matches!(t.ty, Type::Error | Type::Unit) => t.ty,
                    super::Val::Unknown { why, .. } => return why,
                    _ => return self.elsewhere(at, "a value returned from no result"),
                };
                (self.decls.name(&ty), Some(ty))
            }
        };
        let item = self.label.clone();
        let remedy = if self.frame.callable.is_empty() || ty.is_none() {
            format!("write return alone: {item} has no result")
        } else {
            format!("write return alone, or declare {item}'s result type (-> {got})")
        };
        let place = format!("return of {item}");
        let d = self
            .catalog(
                Code::TypeMismatch,
                e.origin,
                &[
                    ("want", "no value"),
                    ("place", &place),
                    ("got", &got),
                    ("expr", self.text(e.origin)),
                ],
            )
            .with_remedy(remedy);
        self.report(d)
    }
}

/// What `e` is, for a message, where it is a value that takes its type
/// from its place: a member or variant written with a leading dot, `none`,
/// a tuple or an array literal. None for any other value.
fn contextual(e: &Expr<'_>) -> Option<String> {
    match &e.kind {
        ExprKind::Member(_) => Some("a member written .name".to_owned()),
        ExprKind::Call(c) if c.callee.is_variant() => Some("a variant written .name".to_owned()),
        ExprKind::Lit(ldh_syntax::ast::LitKind::None, _) => Some("none".to_owned()),
        ExprKind::Tuple(parts) if parts.len() == 2 => Some("v2".to_owned()),
        ExprKind::Tuple(parts) => Some(format!("a tuple of {}", parts.len())),
        ExprKind::List(_) => Some("an array".to_owned()),
        _ => None,
    }
}

impl<'a> Elab<'a, '_> {
    /// D-NEVER-NONE at the `let` clause at `clause` whose value names a
    /// protocol, the set of its live conformers (03 ▸ Protocols 3), which
    /// is no optional, as a pool's name is: `Hp cannot be none here (it
    /// names a protocol), so let Hp always holds` (08 Revision 74's "a
    /// value with a known type that is not optional"; review rv83b F5).
    /// None where `value` names no protocol.
    #[inline(never)]
    pub(super) fn protocol_never_none(
        &mut self,
        pattern: &super::super::stmt::Pattern<'_>,
        (value, unwrap): (&Expr<'a>, bool),
        clause: Origin,
    ) -> Option<Reported> {
        use crate::optional_flow::never::{Form, wording};
        // `let g = Hp else { … }` keeps the walk's D-POOL-TYPE-PLACE for
        // its local, the one report of that fault.
        if !matches!(value.kind, ExprKind::Name(_) | ExprKind::Field(..))
            || clause.sugar == Some(ldh_ir::ast::Sugar::LetElse)
        {
            return None;
        }
        if let Err(why) = self.protocol_named(value)? {
            return Some(why);
        }
        // An unwrapped name's origin is its whole clause, `let Hp`.
        let s = match (unwrap, &value.kind) {
            (true, ExprKind::Name(n)) => *n,
            _ => self.text(value.origin),
        };
        let binder = self.text(pattern.origin);
        // The set has no fields to write `Hp` for `h` in (rulings ▸
        // Eighty-sixth round 4).
        let each;
        let form = if unwrap {
            each = self.each_binder_at(clause, s);
            Form::EachName(&each)
        } else {
            Form::Each(binder)
        };
        let (test, outcome, action) = wording(&form, s, false);
        let d = self.catalog(
            Code::NeverNone,
            clause,
            &[
                ("subject", s),
                ("why", "it names a protocol"),
                ("test", &test),
                ("outcome", outcome),
                ("action", &action),
            ],
        );
        self.report_moved(vec![d]);
        Some(Reported::issued())
    }

    /// Whether `value`, a `let` clause's value typed `v`, is a single
    /// kind's name, its one live actor (03:44), which is no optional.
    pub(super) fn single_kind_value(&self, value: &Expr<'_>, v: &Typed) -> bool {
        matches!(value.kind, ExprKind::Name(_))
            && matches!(v.ty, Type::Kind(_))
            && self.names.by_origin.get(&value.origin) == Some(&Res::Item(Def::Kind))
    }

    /// D-NEVER-NONE at the `let` clause at `clause`, whose value `value`
    /// is a single kind's name, bound by `pattern` (`if let B`, `guard let
    /// B`, `if let b = B`): `B cannot be none here (its type is B), so let
    /// B always holds`, remedy `test B.alive`, since a dead single kind is
    /// what such a test most likely means (question 439 (d)).
    #[inline(never)]
    pub(super) fn single_kind_never_none(
        &mut self,
        pattern: &super::super::stmt::Pattern<'_>,
        (value, unwrap): (&Expr<'_>, bool),
        clause: Origin,
    ) -> Reported {
        let kind = match &value.kind {
            ExprKind::Name(n) => *n,
            _ => "",
        };
        let test = if unwrap {
            format!("let {kind}")
        } else {
            format!("let {} = {kind}", self.text(pattern.origin))
        };
        // A pooled kind's name has no one slot to test (review rv83b F2).
        if let Some(pool) = self.decls.syms.kinds.get(kind).and_then(|s| s.named_pool()) {
            let written = self.text(clause);
            let d = self.catalog_also(
                Code::NotSingleKind,
                clause,
                &[("test", written), ("kind", kind), ("pool", pool)],
            );
            return self.report(d);
        }
        let why = format!("its type is {kind}");
        let action = format!("test {kind}.alive");
        let d = self.catalog(
            Code::NeverNone,
            clause,
            &[
                ("subject", kind),
                ("why", &why),
                ("test", &test),
                ("outcome", "always holds"),
                ("action", &action),
            ],
        );
        // The flow walk judges only a local or parameter, so this is the
        // one report; kept beside the walk's errors (owners.rs ▸ merge).
        self.report_moved(vec![d]);
        Reported::issued()
    }
}
