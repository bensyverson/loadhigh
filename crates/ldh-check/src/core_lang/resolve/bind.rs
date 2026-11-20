//! Binding names: a local's slot, and today's diagnostics at a binder
//! (check.rs ▸ bind): D-MEMBER-TWICE in one scope, D-SHADOWS-LOCAL over an
//! enclosing local, D-SHADOWS-FIELD and D-SHADOWS-BUILTIN.

use ldh_diag::Code;

use super::super::scope::{guards, owner_has_field};
use super::super::stmt::{Pattern, PatternKind};
use super::super::tree::{Ident, Temp};
use super::{Local, LocalKind, Res, Resolver, Slot, Takes};

impl<'a> Resolver<'a, '_> {
    /// Binds `name` as a local of `kind`; `decl` words it in
    /// D-SHADOWS-BUILTIN (`let a`, `parameter a`, `as p`).
    pub fn bind(&mut self, name: Ident<'a>, decl: &str, kind: LocalKind) {
        let text = name.text;
        let field = owner_has_field(self.syms, self.owner, text);
        if self.clause_binding {
            // Judged where the guard binds it again (stmt.rs ▸ rebind).
        } else if text != "_" && !matches!(kind, LocalKind::Param { .. }) {
            if self.scopes.in_innermost(text) {
                let owner = format!("one scope of {}", self.label);
                self.report(
                    Code::MemberTwice,
                    name.span,
                    &[("member", text), ("owner", &owner)],
                );
            } else if let Some(outer) = self.scopes.get(text).copied()
                && !field
            {
                let outer = match outer.kind {
                    LocalKind::Param { .. } => "parameter",
                    _ => "outer local",
                };
                self.report(
                    Code::ShadowsLocal,
                    name.span,
                    &[("name", text), ("outer", outer)],
                );
            }
        }
        if text != "_" && !self.clause_binding {
            if field {
                self.report(Code::ShadowsField, name.span, &[("name", text)]);
            } else if guards(self.owner, text) {
                self.report(
                    Code::ShadowsBuiltin,
                    name.span,
                    &[("decl", decl), ("name", text)],
                );
            }
        }
        // A parameter is found by its index, a rebound guard binder in the
        // slot its clause gave it; any other local takes the next slot.
        let slot = match kind {
            LocalKind::Param { .. } => Slot(u32::MAX),
            _ => self.reuse.pop_front().unwrap_or_else(|| self.slot()),
        };
        if !matches!(kind, LocalKind::Param { .. }) {
            let key = (self.file, name.span.start, name.span.end);
            self.out.binders.insert(key, slot);
        }
        self.scopes.bind(text, Local { kind, slot });
    }

    /// The slots of the names `p` binds, as the scope holds them now.
    pub fn pattern_slots(&self, p: &Pattern<'a>, out: &mut Vec<Slot>) {
        match &p.kind {
            PatternKind::Name(n) => out.extend(self.scopes.get(n.text).map(|l| l.slot)),
            PatternKind::Path { subs, .. } | PatternKind::Member { subs, .. } => {
                for s in subs.iter().flatten() {
                    self.pattern_slots(s, out);
                }
            }
            PatternKind::Tuple(subs) => {
                for s in subs {
                    self.pattern_slots(s, out);
                }
            }
            _ => {}
        }
    }

    /// Binds a hidden local, which no diagnostic sees.
    pub fn bind_temp(&mut self, t: Temp) {
        let slot = self.slot();
        self.temps.insert(t, slot);
        let key = (self.file, self.item_start, t.0);
        self.out.temps.insert(key, slot);
    }

    /// Notes what the written name a hidden local's `value` reads through
    /// resolves to, as an assignable place's base (names.rs ▸ place_res):
    /// a chain write's first link reads `b`, each later one the link
    /// before, so the write place's root is `b`'s.
    pub fn temp_root(&mut self, t: Temp, value: &super::super::tree::Expr<'a>) {
        use super::super::tree::ExprKind;
        let mut at = value;
        while let ExprKind::Field(x, _) | ExprKind::OptField(x, _) | ExprKind::Index(x, _) =
            &at.kind
        {
            at = &**x;
        }
        let root = match at.kind {
            ExprKind::Name(n) => Some(self.place_res(n)),
            ExprKind::Temp(u) => self.temp_roots.get(&u).copied(),
            _ => None,
        };
        if let Some(r) = root {
            self.temp_roots.insert(t, r);
        }
    }

    /// A hidden local's read: its slot. A read before its binding is a
    /// desugarer bug, kept as drift.
    pub fn temp(&mut self, t: Temp, origin: ldh_ir::ast::Origin) {
        match self.temps.get(&t) {
            Some(&slot) => self.record(format!("%{}", t.0), origin, Res::Temp(slot)),
            None => self
                .out
                .drift
                .push(format!("hidden local %{} read before it is bound", t.0)),
        }
    }

    /// Binds the names `p` introduces, as patterns.rs ▸ bind_pattern does,
    /// with `decl` naming the statement (`let`, `for`, `match`). A lone
    /// name in a `match` arm is a binder here; whether the matched type has
    /// a member of that name, which makes it no binder, needs the type.
    pub fn bind_pattern(&mut self, p: &Pattern<'a>, decl: &str) {
        self.bind_pattern_as(p, decl, LocalKind::Let);
    }

    /// As [`Self::bind_pattern`], each name bound as `kind`.
    pub fn bind_pattern_as(&mut self, p: &Pattern<'a>, decl: &str, kind: LocalKind) {
        if let PatternKind::Path { path, .. } = &p.kind
            && let [q, _] = path.as_slice()
        {
            self.undeclared_qualifier(*q);
        }
        match &p.kind {
            PatternKind::Name(n) => {
                let d = format!("{decl} {}", n.text);
                self.bind(*n, &d, kind);
            }
            PatternKind::Temp(t) => self.bind_temp(*t),
            PatternKind::Path { subs, .. } | PatternKind::Member { subs, .. } => {
                for s in subs.iter().flatten() {
                    self.bind_pattern_as(s, decl, kind);
                }
            }
            PatternKind::Tuple(subs) => {
                for s in subs {
                    self.bind_pattern_as(s, decl, kind);
                }
            }
            PatternKind::Wildcard | PatternKind::Keyword(_) | PatternKind::Literal(_) => {}
        }
    }

    /// `Mod.calm` as a pattern, `Mod` declared nowhere: D-UNKNOWN-NAME at
    /// `Mod`, with the declared and local names nearest in spelling (the
    /// rest of a qualified pattern is pattern_rules.rs's). Kept whatever
    /// else is reported, as the walk's was.
    fn undeclared_qualifier(&mut self, q: Ident<'a>) {
        if self.syms.def(q.text).is_none() {
            self.unknown_kept(q, Takes::Any);
        }
    }

    /// D-UNKNOWN-NAME at `q`, a name no check of the walk reports, so kept
    /// whatever else is reported (owners.rs ▸ merge); once per position.
    pub(super) fn unknown_kept(&mut self, q: Ident<'a>, takes: Takes) {
        if !self.unknown_at.insert(q.span.start) {
            return;
        }
        let d = self.unknown_diagnostic(q.text, q.span, takes);
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.kept.push(d.clone());
        self.out.diags.push(d);
    }
}
