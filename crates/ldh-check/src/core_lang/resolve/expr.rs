//! Expressions, calls, arguments and places: each bare name by its
//! position's rule (names.rs), D-UNKNOWN-NAME where today's checker gives
//! it. Member names are left to typing.

use ldh_ir::ast::{FileId, Hidden, Origin, Sugar};

use crate::symbols::Def;

use super::super::tree::{
    Arg, Call, Callee, Expr, ExprKind, Ident, Place, PlaceBase, Seg, Spawn, TemplatePart,
};
use super::{LocalKind, Res, Resolver, Takes};

impl<'a> Resolver<'a, '_> {
    pub fn opt_expr(&mut self, e: Option<&Expr<'a>>) {
        if let Some(e) = e {
            self.expr(e);
        }
    }

    pub fn expr(&mut self, e: &Expr<'a>) {
        match &e.kind {
            // A constant's use, once: a negation's literal inside is a
            // hidden copy.
            ExprKind::Lit(..) | ExprKind::Folded(_) | ExprKind::Unary(..)
                if e.origin.sugar == Some(Sugar::Constant) =>
            {
                if matches!(e.origin.link, ldh_ir::ast::Link::Cst(_)) {
                    self.constant(e.origin, false);
                }
            }
            ExprKind::Name(n) => self.name(n, e.origin),
            ExprKind::Builtin(n) => self.record(*n, e.origin, Res::Builtin),
            ExprKind::Temp(t) => self.temp(*t, e.origin),
            ExprKind::Field(base, _) => match &base.kind {
                ExprKind::Name(n) => {
                    let res = self.field_base_res(n);
                    if !matches!(res, Res::Item(_)) {
                        self.shadows_frame(n, base.origin.span, res);
                    }
                    self.resolved(n, base.origin, res, Takes::Any);
                }
                ExprKind::Lit(..) | ExprKind::Folded(_) | ExprKind::Unary(..)
                    if base.origin.sugar == Some(Sugar::Constant)
                        && matches!(base.origin.link, ldh_ir::ast::Link::Cst(_)) =>
                {
                    self.constant(base.origin, true);
                }
                _ => self.expr(base),
            },
            ExprKind::MapOf(base) => match &base.kind {
                ExprKind::Name(n) => {
                    if let Some(res) = self.map_res(n) {
                        self.resolved(n, base.origin, res, Takes::Any);
                    }
                }
                _ => self.expr(base),
            },
            ExprKind::Binary(..) => self.binary(e),
            ExprKind::OptField(x, _) | ExprKind::Unary(_, x) | ExprKind::Cast(_, x, _) => {
                self.expr(x)
            }
            ExprKind::Is { subject, .. } => self.expr(subject),
            ExprKind::Index(a, b) | ExprKind::Coalesce(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::If(c, a, b) => {
                self.expr(c);
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Template(parts) => {
                for p in parts {
                    if let TemplatePart::Hole { expr, .. } = p {
                        self.opt_expr(expr.as_ref());
                    }
                }
            }
            ExprKind::Call(c) => self.call(c),
            ExprKind::Tuple(xs) | ExprKind::List(xs) => {
                for x in xs {
                    self.expr(x);
                }
            }
            ExprKind::Rule {
                binder,
                lo,
                hi,
                body,
            } => self.rule(*binder, lo, hi, body),
            ExprKind::Spawn(s) => self.spawn(s),
            ExprKind::Await(w) => self.wait(w),
            ExprKind::Lit(..)
            | ExprKind::Folded(_)
            | ExprKind::SceneMap
            | ExprKind::Member(_)
            | ExprKind::TooDeep
            | ExprKind::Missing => {}
        }
    }

    /// A binary operator: its left spine by a loop, as it was built, so a
    /// long chain is no deeper than its deepest operand.
    fn binary(&mut self, e: &Expr<'a>) {
        let mut rights = Vec::new();
        let mut at = e;
        while let ExprKind::Binary(_, l, r) = &at.kind {
            rights.push(&**r);
            at = l;
        }
        self.expr(at);
        for r in rights.into_iter().rev() {
            self.expr(r);
        }
    }

    /// A bare name read as a value.
    fn name(&mut self, n: &'a str, origin: Origin) {
        let res = self.value_res(n);
        self.shadows_frame(n, origin.span, res);
        self.drift_name(n, origin, res);
        self.resolved(n, origin, res, Takes::Value);
    }

    /// Records `res`, reporting D-UNKNOWN-NAME for an unknown name, with
    /// the nearest names of the kind its position `takes`, and
    /// D-AMBIGUOUS-NAME for a name two modules bring in, which is left
    /// unrecorded, as an unknown one is.
    fn resolved(&mut self, n: &'a str, origin: Origin, res: Res, takes: Takes) {
        if res == Res::Unknown {
            self.unknown(n, self.name_span(n, origin.span), takes);
            return;
        }
        if self.ambiguous(n, origin.span) {
            return;
        }
        self.record(n, origin, res);
    }

    /// The name `n` itself where `span`, a name's, starts with it: a chain
    /// write's link spans the path before its `?.` (`bs[0]` of `bs[0]?.hp
    /// = 1`; desugar/chain_write.rs), and what names `bs` points at it
    /// (review rv89 F5).
    fn name_span(&self, n: &str, span: ldh_ir::ast::Span) -> ldh_ir::ast::Span {
        let start = span.start as usize;
        let named = self.parse.source().get(start..).is_some_and(|s| {
            s.starts_with(n) && !s[n.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        });
        if !named || (span.end as usize) < start + n.len() {
            return span;
        }
        ldh_ir::ast::Span {
            start: span.start,
            end: (start + n.len()) as u32,
        }
    }

    /// D-AMBIGUOUS-NAME at `span`, a use of `n` no local or field hides,
    /// where two modules bring `n` in (Symbols::ambiguous_use): kept
    /// whatever else is reported, as the walk's was. Whether it is one.
    pub(super) fn ambiguous(&mut self, n: &'a str, span: ldh_ir::ast::Span) -> bool {
        if self.near(n).is_some() {
            return false;
        }
        let Some(d) = self.syms.ambiguous_use(n, self.span(span)) else {
            return false;
        };
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.kept.push(d.clone());
        self.out.diags.push(d);
        true
    }

    /// `[for i in lo..hi: e]`: the binder in a scope of the body alone.
    fn rule(&mut self, binder: Option<Ident<'a>>, lo: &Expr<'a>, hi: &Expr<'a>, body: &Expr<'a>) {
        self.expr(lo);
        self.expr(hi);
        self.scopes.push();
        if let Some(b) = binder {
            let decl = format!("array rule name {}", b.text);
            self.bind(b, &decl, LocalKind::Let);
            // The binder's slot, for the elaborator's array rule: a token
            // has no CST node, so it is keyed by a hidden origin at its
            // span (elab/constructs.rs ▸ rule_binder).
            if let Some(local) = self.scopes.get(b.text).copied() {
                let at = Origin::hidden(lo.origin.file, b.span, ldh_ir::ast::Hidden::Implied);
                self.record(b.text, at, Res::Local(local.slot));
            }
        }
        self.expr(body);
        self.scopes.pop();
    }

    pub fn call(&mut self, c: &Call<'a>) {
        let res = match &c.callee {
            Callee::Expr(e) => match &e.kind {
                ExprKind::Name(n) => Some(self.callee(n, e.origin)),
                ExprKind::Field(base, m) => {
                    self.expr(e);
                    if let ExprKind::Name(b) = base.kind {
                        self.std_callee(b, *m, e.origin);
                    }
                    None
                }
                _ => {
                    self.expr(e);
                    None
                }
            },
            Callee::Place(p) => match (&p.base, p.segs.as_slice()) {
                (PlaceBase::Name(id), []) => Some(self.callee(id.text, p.origin)),
                (PlaceBase::Name(id), [Seg::Field(m)])
                    if self.std_callee(id.text, *m, p.origin) =>
                {
                    None
                }
                _ => {
                    self.place(p);
                    None
                }
            },
        };
        self.drift_call(c, res);
        for a in c.args.iter().chain(&c.unbound) {
            self.arg(a);
        }
    }

    /// `m.f(…)` for an embedded std module `m` no local or field hides: the
    /// callee is the member's declaration, a name that needs no type
    /// (std_members.rs ▸ std_callee). Recorded at the callee; false when it
    /// is no such call.
    fn std_callee(&mut self, base: &'a str, member: Ident<'a>, origin: Origin) -> bool {
        if self.callee_res(base) != Res::Item(Def::Module) || self.syms.std_module(base).is_none() {
            return false;
        }
        // A member the module lacks is a member's D-UNKNOWN-NAME, typing's.
        let Some((_, def)) = self.syms.std_member(base, member.text) else {
            return true;
        };
        if def.is_callable() {
            self.record(member.text, origin, Res::Item(def));
        }
        true
    }

    /// A callee named bare.
    fn callee(&mut self, n: &'a str, origin: Origin) -> Res {
        let res = self.callee_res(n);
        self.resolved(n, origin, res, Takes::Callee);
        res
    }

    pub fn arg(&mut self, a: &Arg<'a>) {
        match a {
            Arg::Value(e) => self.expr(e),
            Arg::Ref(p) => self.place(p),
            Arg::Written { value, .. } => self.arg(value),
            // A default is resolved once, at its declaration (03:75).
            Arg::Default { .. } | Arg::Missing { .. } => {}
        }
    }

    /// A spawn: its kind must be a kind (expr.rs ▸ spawn), or a protocol
    /// (the root `Actor` among them) spawned into a pool parameter, whose
    /// kind or protocol the elaborator judges (03 ▸ Pool parameters); its
    /// arguments; the pool it names, as a value, recorded at the name's
    /// token, so a name that is no pool is typed by the elaborator and one
    /// that names nothing is D-UNKNOWN-NAME (12 Revision 43).
    pub fn spawn(&mut self, s: &Spawn<'a>) {
        for a in &s.args {
            self.arg(&a.value);
        }
        if let Some(p) = s.pool {
            match self.value_res(p.text) {
                Res::Unknown => self.unknown(p.text, p.span, Takes::Value),
                res => {
                    let at = Origin::hidden(FileId(self.file), p.span, Hidden::Implied);
                    self.record(p.text, at, res);
                }
            }
        }
        let Some(k) = s.kind else { return };
        let into_param = s.pool.is_some_and(|p| {
            matches!(
                self.scopes.get(p.text).map(|l| l.kind),
                Some(super::LocalKind::Param { pool: true, .. })
            )
        });
        let protocol = match self.syms.def(k.text) {
            Some(Def::Protocol) => true,
            None => k.text == "Actor",
            _ => false,
        };
        // The kind of a pool refused for its kind (elab/pool_kind.rs) is
        // that fault, reported once at the pool (review rv77b F1).
        let refused_pools_kind = s.pool.is_some_and(|p| {
            self.value_res(p.text) == Res::Item(Def::Pool)
                && self.syms.refused_pool_kind(p.text, k.text)
        });
        if self.syms.def(k.text) != Some(Def::Kind)
            && !(protocol && into_param)
            && !refused_pools_kind
        {
            self.unknown(k.text, k.span, Takes::Kind);
        }
    }

    /// An assignable place: its base, recorded at the place, as today's
    /// checker keys it; its index expressions.
    pub fn place(&mut self, p: &Place<'a>) {
        match p.base {
            PlaceBase::Name(id) => {
                let res = self.place_res(id.text);
                self.shadows_frame(id.text, id.span, res);
                if res == Res::Unknown {
                    let takes = if p.segs.is_empty() {
                        Takes::Value
                    } else {
                        Takes::Any
                    };
                    self.unknown(id.text, id.span, takes);
                } else if !self.ambiguous(id.text, id.span) {
                    self.record(id.text, p.origin, res);
                }
            }
            PlaceBase::Temp(t) => {
                self.temp(t, p.origin);
                // A chain write's place keeps the CST place's origin, so
                // its key records the written root's resolution, as today's
                // checker records it at the place (review rv43 M3).
                if let (Some(key), Some(entry)) = (
                    p.origin.cst_key(),
                    self.temp_roots.get(&t).and_then(|r| r.entry()),
                ) {
                    self.out.table.insert(key, entry);
                }
            }
            PlaceBase::Missing => {}
        }
        for s in &p.segs {
            if let Seg::Index(e) = s {
                self.expr(e);
            }
        }
    }
}
