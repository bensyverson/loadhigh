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
            let names: Vec<&str> = fields.iter().map(|(f, _)| *f).collect();
            format!(
                "write one pattern per field: {written}({})",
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
        let v = self.synth(e);
        let v = self.settle(v);
        let ty = match v {
            super::Val::Typed(t) if !matches!(t.ty, Type::Error | Type::Unit) => t.ty,
            super::Val::Unknown { why, .. } => return why,
            _ => return self.elsewhere(at, "a value returned from no result"),
        };
        let got = self.decls.name(&ty);
        let item = self.label.clone();
        let remedy = if self.frame.callable.is_empty() {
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
