//! Patterns (design part 12 ▸ Positions: "a `match` scrutinee: `Nothing`;
//! each arm's pattern is looked up in its type"), and the binder of a `let`
//! or a clause. A pattern's shape is no judge's rule: where it does not fit
//! its type, today's checker reports it (patterns.rs, qualified_pattern.rs),
//! so the elaborator reports nothing of its own there ([`Elab::elsewhere`]),
//! except a `none` arm on an optional, which rulings ▸ Sixty-first round 1
//! refuses (on a name unwrapped and then waited on, the flow walk's), and
//! a keyword or text pattern of another type,
//! which no check of the walk reports (review rv75a F2): D-TYPE-MISMATCH,
//! worded by where the pattern stands, as a qualified pattern of another
//! type is (pattern_rules.rs).

use ldh_diag::Code;
use ldh_ir::ast::{Mutability, Origin, Pattern as IrPattern, PatternKind as PK, Type};
use ldh_syntax::ast::LitKind;
use ldh_tables::{Scalar, Value};

use super::super::stmt::{Pattern, PatternKind};
use super::super::tree::Ident;
use super::work::Upstream;
use super::{Elab, Lit, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// A refusal no judge owns: what a check moved here from the walk
    /// reported within `origin` (moved_checks.rs), else a defect where
    /// today's checker accepted the program, else what it reported.
    pub(super) fn elsewhere(&mut self, origin: Origin, what: &str) -> Reported {
        if self.moved_error_within(origin) {
            return Reported::issued();
        }
        if self.old_clean {
            self.defect(origin, format!("refused, though no judge's rule: {what}"))
        } else {
            Reported::upstream(Upstream::Checker)
        }
    }

    /// Pattern `p` matched against a value of type `ty`, its names bound
    /// as `let`s, written in a `decl` (`match`, `if let`, `guard let`,
    /// `let`), which a mismatch's place names.
    pub(super) fn pattern(
        &mut self,
        p: &Pattern<'a>,
        ty: &Type,
        decl: &str,
    ) -> Result<IrPattern, Reported> {
        let kind = match &p.kind {
            PatternKind::Wildcard => PK::Wild,
            PatternKind::Name(id) => {
                if self.decls.member(ty, id.text).is_some() {
                    return Err(self.elsewhere(p.origin, "a member written bare"));
                }
                PK::Bind(self.declare_named(*id, ty.clone(), Mutability::Let, p.origin)?)
            }
            PatternKind::Temp(t) => PK::Bind(self.declare_temp(*t, ty.clone(), p.origin)?),
            PatternKind::Keyword(k) => self.keyword_pattern(k, ty, p.origin, decl)?,
            PatternKind::Literal(text) => self.literal_pattern(text, ty, p.origin, decl)?,
            PatternKind::Path { path, subs } => match path.last() {
                Some(name) => self.member_pattern(*name, subs.as_deref(), ty, (p.origin, decl))?,
                None => return Err(Reported::upstream(Upstream::Parser)),
            },
            PatternKind::Member { name, subs } => {
                self.member_pattern(*name, subs.as_deref(), ty, (p.origin, decl))?
            }
            PatternKind::Tuple(subs) => self.tuple_pattern(subs, ty, p.origin, decl)?,
        };
        Ok(IrPattern {
            ty: ty.clone(),
            origin: p.origin,
            kind,
        })
    }

    fn keyword_pattern(
        &mut self,
        k: &str,
        ty: &Type,
        at: Origin,
        decl: &str,
    ) -> Result<PK, Reported> {
        match (k, ty) {
            ("true" | "false", t) if *t == Type::BOOL => {
                Ok(PK::Const(Value::new(i64::from(k == "true"), Scalar::Bool)))
            }
            // Rulings ▸ Sixty-first round 1: 03 designs no `none` arm.
            ("none", Type::Optional(inner)) => {
                let want = self.decls.name(inner);
                let d = self.catalog(
                    Code::TypeMismatch,
                    at,
                    &[
                        ("want", &want),
                        ("place", &crate::pattern_rules::pattern_place(decl)),
                        ("got", "none"),
                        ("expr", "none"),
                    ],
                );
                Err(self.report(d))
            }
            ("back", Type::Choice) => match self.decls.variant(ty, "Back") {
                Some((variant, _)) => Ok(PK::Variant {
                    variant,
                    fields: Vec::new(),
                }),
                None => Err(self.defect(at, "Choice has no Back".to_owned())),
            },
            ("true" | "false", t) => Err(self.pattern_mismatch(t, "bool", k, (at, decl))),
            // `none` against a name a `let` clause unwrapped, typed here as
            // the plain reference: D-NEVER-NONE where the unwrapping holds,
            // and this refusal where a wait ended it, are the flow walk's,
            // which alone knows which (optional_never.rs ▸ judge_none_arm).
            _ => Err(self.elsewhere(at, "a keyword pattern of another type")),
        }
    }

    /// A number or text written as a pattern, fitted to the matched type.
    fn literal_pattern(
        &mut self,
        text: &str,
        ty: &Type,
        at: Origin,
        decl: &str,
    ) -> Result<PK, Reported> {
        let text = text.trim();
        if text.starts_with('"') || text.starts_with('\'') {
            return match self.literal(LitKind::String, text, at) {
                // A text pattern compares texts as `==` does: D-TEXT-EQUALITY
                // (rulings ▸ Ninety-second round 3, leaf o3jjsG).
                Val::Typed(_) if *ty == Type::Text => {
                    let d = ldh_diag::Diagnostic::from_catalog_alternative(
                        Code::TextEquality,
                        1,
                        self.span(at.file.0, at.span),
                        &[("decl", decl), ("pattern", text)],
                    )
                    .expect("08's third template, filled with its holes");
                    Err(self.report(d))
                }
                Val::Unknown { why, .. } => Err(why),
                _ => Err(self.pattern_mismatch(ty, "text", text, (at, decl))),
            };
        }
        let (neg, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest.trim()),
            None => (false, text),
        };
        let v = if digits.contains('.') {
            self.literal(LitKind::Fixed, text, at)
        } else {
            match crate::expr::parse_int(digits) {
                Some(n) => Val::Lit {
                    lit: Lit::Int(if neg { -n } else { n }),
                    origin: at,
                },
                None => return Err(self.defect(at, format!("an integer pattern {text:?}"))),
            }
        };
        let site = Site::named("pattern", text, at.span);
        match self.fit(v, &Want::Exactly(ty.clone(), site)) {
            Val::Typed(ldh_ir::ast::Expr {
                kind: ldh_ir::ast::ExprKind::Const(c),
                ..
            }) => Ok(PK::Const(c)),
            Val::Unknown { why, .. } => Err(why),
            v => Err(self.defect(v.origin(), "a number pattern left unfitted".to_owned())),
        }
    }

    /// `.m`, `E.m`, `.V(p, …)`, `U.V(p, …)` or `t.ROW` against `ty`.
    fn member_pattern(
        &mut self,
        name: Ident<'a>,
        subs: Option<&[Pattern<'a>]>,
        ty: &Type,
        (at, decl): (Origin, &str),
    ) -> Result<PK, Reported> {
        if let Some(m) = self.decls.member(ty, name.text) {
            return match subs {
                None => Ok(PK::Member(m)),
                Some(s) => Err(self.payload_pattern_count((ty, name.text), s.len(), &[], at)),
            };
        }
        if let Some((variant, payload)) = self.decls.variant(ty, name.text) {
            // A payload variant written bare is D-PATTERN-MISSING-PAYLOAD
            // (pattern_rules.rs).
            let Some(subs) = subs.or(payload.is_empty().then_some(&[])) else {
                return Err(self.elsewhere(at, "a variant pattern's payload count"));
            };
            if subs.len() != payload.len() {
                let n = subs.len();
                return Err(self.payload_pattern_count((ty, name.text), n, &payload, at));
            }
            let mut fields = Vec::new();
            for (sub, (_, fty)) in subs.iter().zip(payload) {
                let Some(fty) = fty else {
                    return Err(self.defect(sub.origin, "a payload with no type".to_owned()));
                };
                fields.push(self.pattern(sub, &fty, decl)?);
            }
            return Ok(PK::Variant { variant, fields });
        }
        if let Type::Row(t, _) = ty
            && let Some(r) = self.decls.row(*t, name.text)
        {
            return Ok(PK::Row(*t, r));
        }
        Err(self.elsewhere(at, "a member pattern its type lacks"))
    }

    /// `(p, q)` against a `v2` or `vel2`.
    fn tuple_pattern(
        &mut self,
        subs: &[Pattern<'a>],
        ty: &Type,
        at: Origin,
        decl: &str,
    ) -> Result<PK, Reported> {
        if !matches!(ty, Type::V2 | Type::Vel2) || subs.len() != 2 {
            return Err(self.tuple_pattern_mismatch(ty, subs.len(), (at, decl)));
        }
        let mut out = Vec::new();
        for (sub, axis) in subs.iter().zip(["x", "y"]) {
            let Some(t) = self.decls.field(ty, axis).and_then(|f| f.ty) else {
                return Err(self.defect(at, format!("no {axis} on a vector")));
            };
            out.push(self.pattern(sub, &t, decl)?);
        }
        Ok(PK::Tuple(out))
    }

    /// D-TYPE-MISMATCH at pattern `written` (of type `got`), standing at
    /// `at` in a `decl`, against a value of type `want`; a check moved here
    /// from the walk that reported within it is that refusal's report.
    pub(super) fn pattern_mismatch(
        &mut self,
        want: &Type,
        got: &str,
        written: &str,
        (at, decl): (Origin, &str),
    ) -> Reported {
        if self.moved_error_within(at) {
            return Reported::issued();
        }
        let want = self.decls.name(want);
        let d = self.catalog(
            Code::TypeMismatch,
            at,
            &[
                ("want", &want),
                ("place", &crate::pattern_rules::pattern_place(decl)),
                ("got", got),
                ("expr", written),
            ],
        );
        self.report(d)
    }
}
