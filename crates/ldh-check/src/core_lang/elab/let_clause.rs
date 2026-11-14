//! A `let` clause of an `if` or `guard` (design part 12 ▸ Positions):
//! its value `Nothing`, optional, its binder taking the value type; in
//! `if let NAME`, NAME narrowed to a slot of its own.

use super::super::resolve::Res;
use super::super::stmt::{Pattern, PatternKind};
use super::super::tree::Expr;
use super::stmts::parser;
use super::{Elab, Reported};
use crate::pattern_rules::PatternAt;
use crate::symbols::Def;
use ldh_ir::ast::{
    Clause as IrClause, Expr as Typed, Origin, Pattern as IrPattern, PatternKind as PK, Type,
};

impl<'a> Elab<'a, '_> {
    /// `let P = e`: `e` optional, `P` matched against its value type. In
    /// `if let NAME`, NAME is narrowed to a slot of its own.
    pub(super) fn let_clause(
        &mut self,
        pattern: &Pattern<'a>,
        value: Option<&Expr<'a>>,
        unwrap: bool,
        origin: Origin,
        of: &str,
    ) -> Result<IrClause, Reported> {
        let value = value.ok_or_else(parser)?;
        if let Some(why) = self.miscounted(pattern, value) {
            self.pattern_rules(pattern.origin, None, PatternAt::Binding, "let");
            return Err(why);
        }
        if let Some(why) = self.never_none_declaration(value, unwrap, origin) {
            return Err(why);
        }
        if let Some(why) = self.protocol_never_none(pattern, (value, unwrap), origin) {
            return Err(why);
        }
        let v = self.synth(value);
        let number = Self::number_literal(&v);
        let decl = if origin.sugar == Some(ldh_ir::ast::Sugar::LetElse) {
            "let".to_owned()
        } else {
            format!("{of} let")
        };
        let v = match self.typed(v) {
            Ok(v) => v,
            Err(why) => {
                self.pattern_rules(pattern.origin, None, PatternAt::Binding, &decl);
                return Err(why);
            }
        };
        let matched = match &v.ty {
            Type::Optional(inner) => (**inner).clone(),
            t => t.clone(),
        };
        self.pattern_rules(pattern.origin, Some(&matched), PatternAt::Binding, &decl);
        self.record_clause(origin, &v);
        let v = self.rechecked(v, value, origin);
        let refutable = !matches!(
            pattern.kind,
            PatternKind::Name(_) | PatternKind::Temp(_) | PatternKind::Wildcard
        );
        // A pattern that can fail to match tests a value of any type (`if
        // let .Heal(t) = a`, 03 Revision 75); a lone binder unwraps an
        // optional.
        let inner = match &v.ty {
            Type::Optional(inner) => (**inner).clone(),
            // A tuple of binders matches every value: no test (question
            // 439's D-TYPE-MISMATCH may follow, the pattern's).
            t if refutable && super::never_none::irrefutable(pattern) => {
                let _ = self.never_none_clause(pattern, (value, unwrap), number, t, origin);
                t.clone()
            }
            t if refutable => t.clone(),
            // `b?.hp = 1` with `b` narrowed: the link never skips, which
            // the flow walk reports from the place's side-table entry, the
            // binding's optional (D-NEVER-NONE; place_base.rs).
            t if origin.sugar == Some(ldh_ir::ast::Sugar::ChainWrite) && self.narrowed_read(&v) => {
                self.chain_narrowed = true;
                t.clone()
            }
            // A spawn into a `recycle` pool, which cannot fail (04 §3 ▸
            // Recycling pools): `let b = spawn K() in p else { … }` binds
            // it, and today's checker gives its `else` W-UNREACHABLE. In
            // `if let` or `guard let` it is D-NEVER-NONE, today's checker's
            // as for any value that is no optional (review rv66c F2).
            t if matches!(v.kind, ldh_ir::ast::ExprKind::Spawn(_))
                && origin.sugar == Some(ldh_ir::ast::Sugar::LetElse) =>
            {
                self.recycling_else_rule(origin);
                t.clone()
            }
            // `if let B` of a single kind (question 439 (d)).
            _ if self.single_kind_value(value, &v) => {
                return Err(self.single_kind_never_none(pattern, (value, unwrap), origin));
            }
            // `if let hp` of a field or a top-level `var`: the resolver's
            // D-UNWRAP-NOT-LOCAL is the clause's one report (review rv85
            // F2).
            _ if unwrap && self.unwraps_no_local(origin) => {
                return Err(self.elsewhere(origin, "an unwrap of a name that is no local"));
            }
            // `b?.hp = 1` with `b` of a type that is no optional: the
            // place's `?.` never skips (optional_chain.rs ▸ place_link).
            t if origin.sugar == Some(ldh_ir::ast::Sugar::ChainWrite)
                && let Some(why) = self.chain_write_never_skips(value, t, origin) =>
            {
                return Err(why);
            }
            t => {
                let t = t.clone();
                return Err(
                    match self.never_none_clause(pattern, (value, unwrap), number, &t, origin) {
                        Some(why) => why,
                        None => {
                            self.elsewhere(value.origin, "a let clause's value that is no optional")
                        }
                    },
                );
            }
        };
        let pattern = match (&pattern.kind, unwrap) {
            (PatternKind::Name(id), true) => {
                let Some(&res) = self.names.by_origin.get(&origin) else {
                    return Err(self.defect(
                        origin,
                        format!("an unwrapped name with no resolution: {}", id.text),
                    ));
                };
                // A field's or top-level `var`'s `let` is D-UNWRAP-NOT-LOCAL
                // (conditions.rs ▸ unwrap_clause); narrowing its `Res`,
                // which names no one declaration, would turn every `var`
                // read after it into this binder. Its uses in the clause's
                // scope draw no second report (review rv67a F11).
                if !matches!(res, Res::Local(_) | Res::Param(_)) {
                    if matches!(res, Res::OwnerField | Res::ActorField | Res::Item(Def::Var)) {
                        let named = self.token_origin(id.span);
                        self.narrow_field(res, inner.clone(), named);
                    }
                    return Err(self.elsewhere(origin, "an unwrap of a name that is no local"));
                }
                let b = self.narrow(res, id.text, inner.clone(), pattern.origin);
                IrPattern {
                    ty: inner,
                    origin: pattern.origin,
                    kind: PK::Bind(b),
                }
            }
            // A lone binder is irrefutable, so binding is its only meaning,
            // though a member of its type is so named (rulings ▸
            // Twenty-fifth round 1: "a bare name is always a name: in a
            // pattern it binds"; review r24's probes).
            (PatternKind::Name(id), false) => IrPattern {
                ty: inner.clone(),
                origin: pattern.origin,
                kind: PK::Bind(self.declare_named(
                    *id,
                    inner,
                    ldh_ir::ast::Mutability::Let,
                    pattern.origin,
                )?),
            },
            _ => self.pattern(pattern, &inner, &decl)?,
        };
        Ok(IrClause::Let { pattern, value: v })
    }

    /// Whether the unwrapped name of the clause at `origin` resolves to no
    /// local or parameter (a field, a top-level `var`): the resolver's
    /// D-UNWRAP-NOT-LOCAL.
    fn unwraps_no_local(&self, origin: Origin) -> bool {
        self.names
            .by_origin
            .get(&origin)
            .is_some_and(|r| !matches!(r, Res::Local(_) | Res::Param(_)))
    }

    /// A narrowed name tested again (`if let b` or `if let s = b` after
    /// `guard let b` and a wait, rulings ▸ Seventy-sixth round 1): the
    /// clause tests the binding's own optional ([`Self::binding_optional`]).
    /// A chain write through a narrowed name keeps the plain reference
    /// (above).
    fn rechecked(&self, v: Typed, value: &Expr<'a>, origin: Origin) -> Typed {
        if origin.sugar == Some(ldh_ir::ast::Sugar::ChainWrite) {
            return v;
        }
        self.binding_optional(v, value)
    }
}
