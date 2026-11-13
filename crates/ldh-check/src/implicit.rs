//! Members written Swift-style (rulings ▸ Twenty-fifth round 1 and 5; 03 ▸
//! Inference, rules 2 and 5): `.down` and `.Fight(target: t)` are typed by
//! the type their context expects, which flows down before they are visited,
//! never searched for. Where the language gives no expected type the checker
//! asks for an annotation (D-ANNOTATION-NEEDED); a bare name written for a
//! member of the expected type is D-BARE-MEMBER (open question 37); a member
//! the type lacks is D-UNKNOWN-NAME. A variant's payload is
//! variant_args.rs's.

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, ImplicitMember, IsExpr, Name, Pattern, PatternShape};

use crate::check::Checker;
use crate::expr::MAX_EXPR_DEPTH;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty};

/// The enum or union an expected type names members of: `Dir?` names
/// `Dir`'s.
#[derive(Clone, Copy)]
pub(crate) enum Members<'t> {
    Enum(&'t str),
    Union(&'t str),
    /// A table's row type, whose members are its row names (rulings ▸
    /// Forty-ninth round 19): by the table's name, which qualifies them
    /// (`foe_kinds.SLIME`), and its integer.
    Row(&'t str, IntTy),
}

impl<'t> Members<'t> {
    pub fn of(want: &'t Ty) -> Option<Self> {
        match want {
            Ty::Enum(e) => Some(Members::Enum(e)),
            Ty::Union(u) => Some(Members::Union(u)),
            Ty::Row(t, int) => Some(Members::Row(t, *int)),
            Ty::Optional(t) => Members::of(t),
            _ => None,
        }
    }

    /// The name that qualifies a member: the type's, or a row's table.
    pub fn name(self) -> &'t str {
        match self {
            Members::Enum(n) | Members::Union(n) | Members::Row(n, _) => n,
        }
    }

    pub fn ty(self) -> Ty {
        match self {
            Members::Enum(n) => Ty::Enum(n.to_owned()),
            Members::Union(n) => Ty::Union(n.to_owned()),
            Members::Row(n, int) => Ty::Row(n.to_owned(), int),
        }
    }

    pub fn what(self) -> &'static str {
        match self {
            Members::Enum(_) => "member",
            Members::Union(_) => "variant",
            Members::Row(..) => "row",
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// Types `e` where its context expects `want` (Unknown when the context's
    /// type is not known to this checker, which absorbs). Only the forms whose
    /// type comes from the context read `want`; any other is typed as usual.
    pub fn expr_expecting(&mut self, e: Expr<'a>, want: &Ty) -> Ty {
        if self.depth >= MAX_EXPR_DEPTH {
            self.too_deep(e);
            return Ty::Unknown;
        }
        self.depth += 1;
        let ty = self.expecting_inner(e, want);
        self.depth -= 1;
        let ty = match ty {
            Some(t) => t,
            None => return self.expr(e),
        };
        let key = self.key(e.syntax());
        self.out.expr_types.insert(key, ty.clone());
        ty
    }

    /// The type of `e` against `want`, or None to type it as usual.
    fn expecting_inner(&mut self, e: Expr<'a>, want: &Ty) -> Option<Ty> {
        Some(match e {
            Expr::Member(m) => {
                let ty = self.implicit_member(m, want);
                if let Some(name) = m.name() {
                    self.bare_variant_value(m.syntax(), want, name);
                }
                ty
            }
            Expr::Call(c) => match c.callee() {
                // `rand` types as a literal does (rulings ▸ Twenty-ninth
                // round 11): its literal bounds take an integer expected
                // type, and any other known one is checked as a literal's
                // would be (builtins.rs ▸ rand_type).
                Some(Expr::Name(n))
                    if want.is_known()
                        && n.name().is_some_and(|w| w.text == "rand")
                        && self.syms.def("rand").is_none() =>
                {
                    self.rand_want = Some(want.clone());
                    let ty = self.expr(e);
                    self.rand_want = None;
                    ty
                }
                Some(Expr::Member(m)) => {
                    let ty = self.implicit_member(m, want);
                    self.variant_args(c, want, m.name());
                    ty
                }
                Some(Expr::Name(n)) => {
                    let name = n.name()?;
                    let ty = self.bare_member(name, want)?;
                    self.variant_args(c, want, Some(name));
                    ty
                }
                _ => return None,
            },
            Expr::Name(n) => self.name_expecting(n, want)?,
            Expr::Field(f) => self.variant_of_another_type(f, want)?,
            Expr::Paren(p) => match p.inner() {
                Some(inner) => self.expr_expecting(inner, want),
                None => Ty::Unknown,
            },
            // `if c { .up } else { .down }`: each value is the whole
            // expression's, so each expects its type.
            Expr::If(i) => self.if_expecting(i, want),
            Expr::List(l) => {
                let Ty::Array(elem, _) = want else {
                    return None;
                };
                self.list_items(l, Some(elem))
            }
            Expr::Rule(r) => self.array_rule(r, want),
            Expr::Tuple(t) => self.tuple_expecting(t, want)?,
            Expr::Unary(u) => self.complement_expecting(u, want)?,
            Expr::Binary(b) => self.shift_expecting(b, want)?,
            _ => return None,
        })
    }

    /// `if c { a } else { b }` typed against `want`, as expr.rs ▸ if_value
    /// types it with none. Out of line: this runs once per nested call
    /// (tests/depth.rs).
    #[inline(never)]
    fn if_expecting(&mut self, i: ldh_syntax::ast::IfExpr<'a>, want: &Ty) -> Ty {
        let guards = self.guarded.len();
        if let Some(c) = i.cond() {
            self.condition(c);
            self.collect_guards(c);
        }
        let a = i
            .then_value()
            .map_or(Ty::Unknown, |v| self.expr_expecting(v, want));
        self.guarded.truncate(guards);
        let b = i
            .else_value()
            .map_or(Ty::Unknown, |v| self.expr_expecting(v, want));
        // A chained branch makes the whole optional (review rv31 F3); else
        // an `if` of literals takes the place's type (review rv32).
        if crate::chain_misuse::is_chained_value(&a) || crate::chain_misuse::is_chained_value(&b) {
            crate::chain_misuse::branches(a, b)
        } else {
            crate::literal_fit::arms_type(a, b, want)
        }
    }

    /// `var m: Mode = Act.Move`: a variant of another type than the
    /// context's is that mismatch alone (the caller's), not also a missing
    /// payload (review rv11 L3). Its type; None for any other field access,
    /// typed as usual. Out of line: this runs once per nested call
    /// (tests/depth.rs).
    #[inline(never)]
    fn variant_of_another_type(
        &mut self,
        f: ldh_syntax::ast::FieldExpr<'a>,
        want: &Ty,
    ) -> Option<Ty> {
        let u = self.qualifying_union(f)?;
        if !want.is_known() || Members::of(want).is_some_and(|m| m.name() == u) {
            return None;
        }
        let was = self.mark_quiet(Expr::Field(f));
        let ty = self.expr(Expr::Field(f));
        self.quiet_payload = was;
        Some(ty)
    }

    /// `.name` against `want`: the type when `want` names an enum or union
    /// that has the member; D-UNKNOWN-NAME when it lacks it, or when `want`
    /// is a known type with no members at all (`let x: u8 = .up`, 03 ▸
    /// Inference, rule 2); Unknown, silently, when `want` is not known
    /// (rule 4).
    fn implicit_member(&mut self, m: ImplicitMember<'a>, want: &Ty) -> Ty {
        let Some(name) = m.name() else {
            return Ty::Unknown;
        };
        let Some(members) = Members::of(want) else {
            self.member_of_memberless(want, name);
            return Ty::Unknown;
        };
        if self.has_member(members, name.text) {
            members.ty()
        } else {
            self.unknown_member(members.name(), name);
            Ty::Unknown
        }
    }

    /// D-UNKNOWN-NAME for `.name` where `want` is a known type with no
    /// members (`u8.up`); nothing when `want` is not known. A literal's type
    /// is named by its default (`u8`), never by its value.
    fn member_of_memberless(&mut self, want: &Ty, name: Name<'a>) {
        if matches!(want, Ty::Unknown | Ty::Unit) {
            return;
        }
        let ty = want.clone().defaulted().to_string();
        let qualified = format!("{ty}.{}", name.text);
        self.report_unknown(&qualified, "", name.token.start, name.token.end());
        if let Some(d) = self.out.diags.pop() {
            let remedy = crate::nearest::memberless_remedy(&ty, name.text);
            self.out.diags.push(d.with_remedy(remedy));
        }
    }

    /// `Q.member` where `Q` names no enum or union: D-UNKNOWN-NAME on `Q`
    /// when it is not declared, else on the whole path (`Rr.calm`, `Rr` a
    /// record). An imported name or a module's member is not read here, so
    /// it says nothing. False when `Q` is an enum or union.
    pub fn qualifier_names_nothing(&mut self, q: Name<'a>, member: Name<'a>) -> bool {
        match self.syms.def(q.text) {
            Some(Def::Enum | Def::Union) => false,
            Some(Def::Imported | Def::Module) => true,
            Some(_) => {
                let qualified = format!("{}.{}", q.text, member.text);
                self.report_unknown(&qualified, "", q.token.start, member.token.end());
                true
            }
            None => {
                self.unknown(q);
                true
            }
        }
    }

    /// Whether the enum or union has a member or variant named `name`.
    pub fn has_member(&self, members: Members<'_>, name: &str) -> bool {
        match members {
            Members::Enum(e) => self
                .syms
                .enum_members(e)
                .is_some_and(|ms| ms.contains(&name)),
            Members::Union(u) => self
                .syms
                .unions
                .get(u)
                .is_some_and(|vs| vs.iter().any(|v| v.name == name)),
            Members::Row(t, _) => self
                .syms
                .tables
                .get(t)
                .is_some_and(|s| s.names.contains(&name)),
        }
    }

    /// D-UNKNOWN-NAME for member `name` that type `ty` lacks, named with its
    /// type (`Dir.sideways`), the nearest members suggested.
    pub fn unknown_member(&mut self, ty: &str, name: Name<'a>) {
        let members: Vec<&str> = match self.syms.enum_members(ty) {
            Some(ms) => ms.clone(),
            None => match self.syms.unions.get(ty) {
                Some(vs) => vs.iter().map(|v| v.name).collect(),
                None => self
                    .syms
                    .tables
                    .get(ty)
                    .map(|t| t.names.clone())
                    .unwrap_or_default(),
            },
        };
        let qualified = format!("{ty}.{}", name.text);
        let near: Vec<String> = crate::nearest::closest(name.text, members.iter().copied())
            .into_iter()
            .map(|m| format!("{ty}.{m}"))
            .collect();
        self.report_unknown(
            &qualified,
            &near.join(", "),
            name.token.start,
            name.token.end(),
        );
        if let Some(r) = self.syms.part_variant_remedy(ty, name.text)
            && let Some(d) = self.out.diags.pop()
        {
            self.out.diags.push(d.with_remedy(r));
        }
    }

    /// A bare `name` where `want` is expected: D-UNKNOWN-FRAME where a look
    /// of the actor's sprite is expected and the name resolves to nothing
    /// (rulings ▸ Forty-third round 1), else as [`Self::bare_member`].
    pub(crate) fn bare_name_expecting(&mut self, name: Name<'a>, want: &Ty) -> Option<Ty> {
        if self.unknown_bare_look(name, want) {
            return Some(Ty::Unknown);
        }
        self.bare_member(name, want)
    }

    /// D-BARE-MEMBER where a bare `name` that names nothing in scope is a
    /// member of the type `want` names: the fix writes the dot. A frame of
    /// the actor's sprite does not stop it: the expected type's member is
    /// meant (rulings ▸ Forty-second round 4; review rv14 H1). The member's
    /// type, or None when it is not such a name.
    pub fn bare_member(&mut self, name: Name<'a>, want: &Ty) -> Option<Ty> {
        let members = Members::of(want)?;
        if self.name_declared(name.text) || !self.has_member(members, name.text) {
            return None;
        }
        self.report_bare_member(name, members);
        Some(members.ty())
    }

    /// Reports D-BARE-MEMBER on `name`, with the fix that writes its dot.
    pub fn report_bare_member(&mut self, name: Name<'a>, members: Members<'_>) {
        let start = name.token.start;
        let d = self
            .diagnostic(
                Code::BareMember,
                start,
                name.token.end(),
                &[
                    ("name", name.text),
                    ("what", members.what()),
                    ("ty", members.name()),
                ],
            )
            .with_fix(self.parse.span(start, start), "", ".")
            .expect("D-BARE-MEMBER is fixable");
        self.out.diags.push(d);
    }

    /// `x is .Fire`, `x is Action.Fire`: the variant must be one of the
    /// operand's own type (03 ▸ Inference, rule 2), so a variant it lacks is
    /// D-UNKNOWN-NAME, and a qualifier naming another enum or union is
    /// D-TYPE-MISMATCH. An operand of Unknown type says nothing.
    pub fn is_test(&mut self, i: IsExpr<'a>) -> Ty {
        let ty = i.operand().map_or(Ty::Unknown, |o| self.expr(o));
        let Some(variant) = i.variant() else {
            return Ty::Bool;
        };
        if let Some(q) = i.qualifier()
            && self.qualifier_names_nothing(q, variant)
        {
            return Ty::Bool;
        }
        let Some(members) = Members::of(&ty) else {
            match i.qualifier() {
                Some(q) if ty.is_known() => {
                    let want = ty.clone().defaulted().to_string();
                    self.is_of_another_type(i, &want, q, variant);
                }
                Some(q) => {
                    if let Some(def) = self.syms.def(q.text) {
                        self.qualified_member(def, q.text, variant);
                    }
                }
                None => self.member_of_memberless(&ty, variant),
            }
            return Ty::Bool;
        };
        if let Some(q) = i.qualifier()
            && q.text != members.name()
        {
            self.is_of_another_type(i, members.name(), q, variant);
            return Ty::Bool;
        }
        if !self.has_member(members, variant.text) {
            self.unknown_member(members.name(), variant);
        }
        Ty::Bool
    }

    /// D-TYPE-MISMATCH for `x is Q.variant` where `Q` is not `x`'s type.
    fn is_of_another_type(&mut self, i: IsExpr<'a>, want: &str, q: Name<'a>, variant: Name<'a>) {
        let (start, end) = i.syntax().range();
        let written = &self.parse.source()[q.token.start..variant.token.end()];
        let d = self.diagnostic(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", want),
                ("place", "an is test"),
                ("got", q.text),
                ("expr", written),
            ],
        );
        // The elaborator gives the same diagnostic (constructs.rs ▸
        // is_of_another_type), so shadow mode takes it from there alone
        // (review rv47 S3).
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-TYPE-AS-VALUE: enum or union `name` written alone where a value
    /// stands (rulings ▸ Fortieth round 14); Unknown. Out of line, so the
    /// frame of the recursion over expressions stays small (tests/depth.rs).
    #[inline(never)]
    pub fn type_as_value(&mut self, def: Def, written: Name<'a>) -> Ty {
        let name = written.text;
        let (kind, what, first) = match def {
            Def::Enum => (
                "enum",
                "members",
                self.syms
                    .enum_members(name)
                    .and_then(|m| m.first().map(|m| m.to_string())),
            ),
            _ => ("union", "variants", self.union_example(name)),
        };
        let example = format!("{name}.{}", first.as_deref().unwrap_or("…"));
        self.report(
            Code::TypeAsValue,
            written.token.start,
            written.token.end(),
            &[
                ("name", name),
                ("kind", kind),
                ("what", what),
                ("example", &example),
            ],
        );
        Ty::Unknown
    }

    /// `Mood.calm`, `Action.Run`: the enum's or union's type, after checking
    /// that it has the member (D-UNKNOWN-NAME, `Mood.nosuch`).
    pub fn qualified_member(&mut self, def: Def, ty: &str, member: Name<'a>) -> Ty {
        let members = match def {
            Def::Enum => Members::Enum(ty),
            Def::Union => Members::Union(ty),
            _ => return Ty::Unknown,
        };
        if !self.has_member(members, member.text) {
            self.unknown_member(ty, member);
        }
        members.ty()
    }
}

/// The name a pattern binds when it is a single name.
pub(crate) fn single_binder(p: Pattern<'_>) -> Option<Name<'_>> {
    match p.shape() {
        PatternShape::Path { path, subs: None } if path.len() == 1 => Some(path[0]),
        _ => None,
    }
}
