//! User errors in bodies the elaborator refused only as D-CHECKER-GAP
//! until question 432 gave them a diagnostic (rulings ▸ Eighty-second
//! round 3; part 12 ▸ Where the checks no judge owns live): where a value
//! meets a place it cannot fill, D-TYPE-MISMATCH with a place of its own (a
//! pool's slot written whole, a range or `back` as a value, `&` to a
//! parameter that is not `inout`, a call of what is no callable, a `let`
//! tuple pattern over a value that is no vector); `self` outside an actor
//! and a method no type has, D-UNKNOWN-NAME. The declarations' are
//! gap_decls.rs's. The walk over the CST judges none of them, so each is
//! the elaborator's alone, and a code no judge owns goes through
//! `report_moved` (owners.rs ▸ merge).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Origin, Span, Type};

use super::super::resolve::Res;
use super::super::tree::{Arg, Call, Callee, Expr, ExprKind, Ident};
use super::{Elab, Reported, Val, Want};
use crate::symbols::Def;
use ldh_syntax::ast::LitKind;

impl<'a> Elab<'a, '_> {
    /// D-TYPE-MISMATCH at `e`, a range or `back`, which is no value,
    /// typed against `want`: `expected u8 in var n, found a range (0..3)`.
    /// A range's bounds are judged first, as operands of one type.
    #[inline(never)]
    pub(super) fn no_value_form(&mut self, e: &Expr<'a>, want: &Want) -> Val {
        if !self.range_bounds(e) {
            return Val::unknown(e.origin, Reported::issued());
        }
        let (wanted, place) = match want {
            Want::Exactly(t, site) => (self.decls.name(t), Some(site.place.clone())),
            Want::Bool(site) => ("bool".to_owned(), Some(site.place.clone())),
            Want::Integer(site) => ("an integer".to_owned(), Some(site.place.clone())),
            Want::Unsigned(site) => ("an unsigned integer".to_owned(), Some(site.place.clone())),
            Want::Nothing => ("a value".to_owned(), None),
        };
        let why = self.no_value_report(e, &wanted, place.as_deref());
        Val::unknown(e.origin, why)
    }

    /// Whether `e` is a form that is no value: a range, or `back`.
    pub(super) fn is_no_value_form(e: &Expr<'_>) -> bool {
        matches!(
            e.kind,
            ExprKind::Binary(
                ldh_syntax::ast::BinOp::Range | ldh_syntax::ast::BinOp::RangeIncl,
                ..
            ) | ExprKind::Lit(LitKind::Back, _)
        )
    }

    /// [`Self::no_value_form`] for the value of a `let` with no written
    /// type binding `name`: `expected a value in local r, found a range
    /// (0..3)`.
    #[inline(never)]
    pub(super) fn no_value_local(&mut self, e: &Expr<'a>, name: &str) -> Reported {
        if !self.range_bounds(e) {
            return Reported::issued();
        }
        let place = (name != "_").then(|| format!("local {name}"));
        self.no_value_report(e, "a value", place.as_deref())
    }

    /// A range's bounds judged as operands of one type (operands_range.rs):
    /// false where they were refused, whose report is then the range's
    /// one (one fault, one error), true for `back`.
    fn range_bounds(&mut self, e: &Expr<'a>) -> bool {
        match &e.kind {
            ExprKind::Binary(op, lo, hi) => self.range(e.origin, *op, lo, hi).is_some(),
            _ => true,
        }
    }

    /// Where a bound of a range is itself a range or `back`, that bound
    /// refused as a bound, `expected an integer in bound of a range, found
    /// a range (0..3)`, and the other typed for its own errors: true then.
    #[inline(never)]
    pub(super) fn no_value_bound(&mut self, lo: &Expr<'a>, hi: &Expr<'a>) -> bool {
        let (bad_lo, bad_hi) = (Self::is_no_value_form(lo), Self::is_no_value_form(hi));
        if !bad_lo && !bad_hi {
            return false;
        }
        for (b, bad) in [(lo, bad_lo), (hi, bad_hi)] {
            if bad && self.range_bounds(b) {
                self.no_value_report(b, "an integer", Some("bound of a range"));
            } else {
                let _ = self.synth(b);
            }
        }
        true
    }

    fn no_value_report(&mut self, e: &Expr<'a>, wanted: &str, place: Option<&str>) -> Reported {
        let expr = self.text(e.origin).to_owned();
        let (got, remedy) = match e.kind {
            ExprKind::Lit(LitKind::Back, _) => (
                "back",
                "back is no value; a menu's Back is the Choice variant, written .Back".to_owned(),
            ),
            _ => {
                let bare = expr.trim_start_matches('(').trim_end_matches(')');
                (
                    "a range",
                    format!("a range is only a for loop's sequence: for i in {bare} {{ … }}"),
                )
            }
        };
        let message = match place {
            Some(p) => format!("expected {wanted} in {p}, found {got} ({expr})"),
            None => format!("expected {wanted} here, found {got} ({expr})"),
        };
        let d = Diagnostic::new(
            Code::TypeMismatch,
            self.span(e.origin.file.0, e.origin.span),
            message,
        )
        .with_remedy(remedy);
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `a`, an `&` argument bound to parameter `param`
    /// of `callee`, of type `ty`, which is not `inout`: `expected u8 in
    /// argument x of q, found a lent place (&n)`.
    #[inline(never)]
    pub(super) fn lent_to_value(
        &mut self,
        a: &Arg<'a>,
        (param, callee): (&str, &str),
        ty: &Type,
    ) -> Reported {
        let at = self.with_ampersand(self.arg_origin(a));
        let expr = self.text(at).to_owned();
        let place = expr.trim_start_matches('&').trim();
        let wanted = self.decls.name(ty);
        let message = format!(
            "expected {wanted} in argument {param} of {callee}, found a lent place ({expr})"
        );
        let remedy = format!(
            "drop the &: {param} of {callee} is not inout, so {callee} takes the value of {place}"
        );
        let d = Diagnostic::new(Code::TypeMismatch, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        self.report(d)
    }

    /// `at`, a lent place's origin, widened to the `&` written before it.
    fn with_ampersand(&self, at: Origin) -> Origin {
        let src = self
            .files
            .get(at.file.0 as usize)
            .map(|f| f.source())
            .unwrap_or_default();
        let before = src.get(..at.span.start as usize).unwrap_or_default();
        let trimmed = before.trim_end();
        match trimmed.strip_suffix('&') {
            Some(rest) => Origin {
                span: Span {
                    start: rest.len() as u32,
                    end: at.span.end,
                },
                ..at
            },
            None => at,
        }
    }

    /// D-TYPE-MISMATCH at `at`, a pool's slot `text` written whole (an
    /// assignment, a compound one, or lent `inout`), the pool `pool` of
    /// kind `kind`: a slot changes only by `spawn` and `kill`.
    #[inline(never)]
    pub(super) fn slot_written(
        &mut self,
        at: Origin,
        text: &str,
        (pool, kind): (&str, &str),
    ) -> Reported {
        let message = format!(
            "expected a variable, a field or an element in a write, found a slot of pool {pool} ({text})"
        );
        let remedy = format!(
            "kill the member to empty its slot (if let s = {text} {{ kill s }}), or spawn {kind}(…) in {pool} to fill one"
        );
        let d = Diagnostic::new(Code::TypeMismatch, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `let (a, b) = m` with no written type, which the
    /// desugarer destructures as a vector through hidden `pattern`, where
    /// `m`'s type `ty` is no vector (desugar/binding.rs ▸ let_stmt). None
    /// for any other binding.
    #[inline(never)]
    pub(super) fn no_vector_destructured(
        &mut self,
        pattern: &super::super::stmt::Pattern<'a>,
        ty: &Type,
    ) -> Option<Reported> {
        let sugar = pattern.origin.sugar == Some(ldh_ir::ast::Sugar::VectorDestructure);
        if !sugar || matches!(ty, Type::V2 | Type::Vel2 | Type::Error) {
            return None;
        }
        Some(self.tuple_pattern_mismatch(ty, 2, (pattern.origin, "let")))
    }

    /// [`Self::slot_written`] for a pool parameter's slot, the pool at
    /// `base` of type `t` indexed by `ix`; None for any other type.
    #[inline(never)]
    pub(super) fn param_slot_written(
        &mut self,
        base: Origin,
        ix: &Expr<'a>,
        t: &Type,
    ) -> Option<Reported> {
        let kind = match t {
            Type::Pool(k) => self.decls.name(&Type::Kind(*k)),
            Type::ProtocolPool(q) => self.decls.name(&Type::Protocol(*q)),
            _ => return None,
        };
        let at = self.through_bracket(base, ix.origin.span.end);
        let text = self.text(at).to_owned();
        let pool = self.text(base).to_owned();
        Some(self.slot_written(at, &text, (&pool, &kind)))
    }

    /// The span of place text `p_start..` up to the `]` closing an index
    /// whose expression ends at `end`.
    pub(super) fn through_bracket(&self, at: Origin, end: u32) -> Origin {
        let src = self
            .files
            .get(at.file.0 as usize)
            .map(|f| f.source())
            .unwrap_or_default();
        let close = src
            .get(end as usize..)
            .and_then(|rest| rest.find(']'))
            .map_or(end, |i| end + i as u32 + 1);
        Origin {
            span: Span {
                start: at.span.start,
                end: close,
            },
            ..at
        }
    }

    /// D-TYPE-MISMATCH at call `c`'s callee `n`, resolved as `res`, which
    /// is no callable (a kind, a scene, a pool, an enum, a variable):
    /// `expected a callable in a call, found the kind Ball (Ball)`. None
    /// where the callee is no such name, which stays the checker's gap.
    #[inline(never)]
    pub(super) fn not_a_callee(&mut self, c: &Call<'a>, n: &str, res: Res) -> Option<Val> {
        let at = match &c.callee {
            Callee::Expr(e) => e.origin,
            Callee::Place(p) => p.origin,
        };
        let (got, remedy) = match res {
            Res::Item(Def::Kind) => (
                format!("the kind {n}"),
                format!("spawn {n}(…) in a pool of {n}: a kind's actors are made by spawn"),
            ),
            Res::Item(Def::Scene) => (format!("the scene {n}"), format!("goto {n} to run it")),
            Res::Item(Def::Pool) => (
                format!("the pool {n}"),
                format!("spawn into {n}, or read one member: {n}[0]"),
            ),
            Res::Item(Def::Enum) => (
                format!("the enum {n}"),
                format!("name one member: {n}.<member>"),
            ),
            Res::Item(Def::Var | Def::Const) | Res::Local(_) | Res::Param(_) => {
                let ty = match self.name(n, at) {
                    Val::Typed(t) if !matches!(t.ty, Type::Error) => self.decls.name(&t.ty),
                    _ => return None,
                };
                let remedy = format!("call a fn, a proc or a record here; {n} is a {ty}");
                (ty, remedy)
            }
            _ => return None,
        };
        self.drop_args(c);
        let message = format!("expected a callable in a call, found {got} ({n})");
        let d = Diagnostic::new(Code::TypeMismatch, self.span(at.file.0, at.span), message)
            .with_remedy(remedy);
        Some(Val::unknown(c.origin, self.report(d)))
    }

    /// D-UNKNOWN-NAME at `self` read outside an actor, where it names
    /// nothing (02 ▸ built-in names: an actor's own names only inside one).
    #[inline(never)]
    pub(super) fn self_outside_actor(&mut self, origin: Origin) -> Val {
        let d = Diagnostic::new(
            Code::UnknownName,
            self.span(origin.file.0, origin.span),
            "self is the actor running the code, which only an actor's own bodies read".to_owned(),
        )
        .with_remedy("take the actor as a parameter, and name it; a bare kill in a proc ends the calling actor".to_owned());
        self.report_moved(vec![d]);
        Val::unknown(origin, Reported::issued())
    }

    /// D-UNKNOWN-NAME at method `m` called on a value of type `ty`, which
    /// has no methods and no member `m` (`v2.len is not declared`). None
    /// for a type with such a member, or a sequence, which stays a gap.
    #[inline(never)]
    pub(super) fn no_method_on(&mut self, ty: &Type, m: Ident<'a>) -> Option<Reported> {
        // An array's `len` is a member read, not called (03 ▸ Arrays).
        if matches!(ty, Type::Array(..)) && m.text == "len" {
            let at = self.token_origin(m.span);
            let message = format!(
                "expected a callable in a call, found the member len of {} (len)",
                self.decls.name(ty)
            );
            let d = Diagnostic::new(Code::TypeMismatch, self.span(at.file.0, at.span), message)
                .with_remedy("read it without parentheses: .len".to_owned());
            return Some(self.report(d));
        }
        if matches!(
            ty,
            Type::Error | Type::Array(..) | Type::Ring(..) | Type::Pool(_) | Type::ProtocolPool(_)
        ) || self.decls.field(ty, m.text).is_some()
        {
            return None;
        }
        let name = format!("{}.{}", self.decls.name(ty), m.text);
        let at = self.token_origin(m.span);
        let d = self.catalog_also(Code::UnknownName, at, &[("name", &name)]);
        self.report_moved(vec![d]);
        Some(Reported::issued())
    }

    /// [`Self::no_method_on`] for call statement `c`, `name.m(…)` with
    /// `name` a local, a parameter or a global: None for any other callee.
    #[inline(never)]
    pub(super) fn no_method_place(
        &mut self,
        c: &Call<'a>,
        p: &super::super::tree::Place<'a>,
        m: Ident<'a>,
    ) -> Option<Val> {
        let (super::super::tree::PlaceBase::Name(id), [_]) = (p.base, p.segs.as_slice()) else {
            return None;
        };
        let res = *self.names.by_origin.get(&p.origin)?;
        if !matches!(
            res,
            Res::Local(_) | Res::Param(_) | Res::Item(Def::Var | Def::Const)
        ) {
            return None;
        }
        let Val::Typed(t) = self.name(id.text, p.origin) else {
            return None;
        };
        let why = self.no_method_on(&t.ty, m)?;
        self.drop_args(c);
        Some(Val::unknown(c.origin, why))
    }
}
