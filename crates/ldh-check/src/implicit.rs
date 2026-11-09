//! Members written Swift-style (rulings ▸ Twenty-fifth round 1 and 5; 03 ▸
//! Inference, rules 2 and 5): `.down` and `.Fight(target: t)` are typed by
//! the type their context expects, which flows down before they are visited,
//! never searched for. Where the language gives no expected type the checker
//! asks for an annotation (D-ANNOTATION-NEEDED); a bare name written for a
//! member of the expected type is D-BARE-MEMBER (open question 37); a member
//! the type lacks is D-UNKNOWN-NAME.

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, CallExpr, Expr, ImplicitMember, Name, Pattern, PatternShape};

use crate::check::Checker;
use crate::expr::MAX_EXPR_DEPTH;
use crate::symbols::Def;
use crate::ty::Ty;

/// The enum or union an expected type names members of: `Dir?` names
/// `Dir`'s.
#[derive(Clone, Copy)]
pub(crate) enum Members<'t> {
    Enum(&'t str),
    Union(&'t str),
}

impl<'t> Members<'t> {
    pub fn of(want: &'t Ty) -> Option<Self> {
        match want {
            Ty::Enum(e) => Some(Members::Enum(e)),
            Ty::Union(u) => Some(Members::Union(u)),
            Ty::Optional(t) => Members::of(t),
            _ => None,
        }
    }

    pub fn name(self) -> &'t str {
        match self {
            Members::Enum(n) | Members::Union(n) => n,
        }
    }

    pub fn ty(self) -> Ty {
        match self {
            Members::Enum(n) => Ty::Enum(n.to_owned()),
            Members::Union(n) => Ty::Union(n.to_owned()),
        }
    }

    pub fn what(self) -> &'static str {
        match self {
            Members::Enum(_) => "member",
            Members::Union(_) => "variant",
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// Types `e` where its context expects `want` (Unknown when the context's
    /// type is not known to this checker, which absorbs). Only the forms whose
    /// type comes from the context read `want`; any other is typed as usual.
    pub fn expr_expecting(&mut self, e: Expr<'a>, want: &Ty) -> Ty {
        if self.depth >= MAX_EXPR_DEPTH {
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
            Expr::Member(m) => self.implicit_member(m, want),
            Expr::Call(c) => match c.callee() {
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
            Expr::Name(n) => self.bare_member(n.name()?, want)?,
            Expr::Paren(p) => match p.inner() {
                Some(inner) => self.expr_expecting(inner, want),
                None => Ty::Unknown,
            },
            Expr::List(l) => {
                let Ty::Array(elem, _) = want else {
                    return None;
                };
                for item in l.items() {
                    self.expr_expecting(item, elem);
                }
                Ty::Unknown
            }
            _ => return None,
        })
    }

    /// `.name` against `want`: the type when `want` names an enum or union
    /// that has the member; D-UNKNOWN-NAME when it lacks it; Unknown, silently,
    /// when `want` names neither (03 ▸ Inference, rule 4).
    fn implicit_member(&mut self, m: ImplicitMember<'a>, want: &Ty) -> Ty {
        let (Some(name), Some(members)) = (m.name(), Members::of(want)) else {
            return Ty::Unknown;
        };
        if self.has_member(members, name.text) {
            members.ty()
        } else {
            self.unknown_member(members.name(), name);
            Ty::Unknown
        }
    }

    /// Whether the enum or union has a member or variant named `name`.
    pub fn has_member(&self, members: Members<'_>, name: &str) -> bool {
        match members {
            Members::Enum(e) => self.syms.enums.get(e).is_some_and(|ms| ms.contains(&name)),
            Members::Union(u) => self
                .syms
                .unions
                .get(u)
                .is_some_and(|vs| vs.iter().any(|v| v.name == name)),
        }
    }

    /// D-UNKNOWN-NAME for member `name` that type `ty` lacks, named with its
    /// type (`Dir.sideways`), the nearest members suggested.
    pub fn unknown_member(&mut self, ty: &str, name: Name<'a>) {
        let members: Vec<&str> = match self.syms.enums.get(ty) {
            Some(ms) => ms.clone(),
            None => self
                .syms
                .unions
                .get(ty)
                .map(|vs| vs.iter().map(|v| v.name).collect())
                .unwrap_or_default(),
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
    }

    /// D-BARE-MEMBER where a bare `name` that names nothing in scope is a
    /// member of the type `want` names: the fix writes the dot. The member's
    /// type, or None when it is not such a name.
    pub fn bare_member(&mut self, name: Name<'a>, want: &Ty) -> Option<Ty> {
        let members = Members::of(want)?;
        if self.name_exists(name.text) || !self.has_member(members, name.text) {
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

    /// Types a variant's payload arguments, `.Fight(target: t)`, against its
    /// fields, by label or else by position.
    fn variant_args(&mut self, c: CallExpr<'a>, want: &Ty, name: Option<Name<'a>>) {
        let fields: Vec<Ty> = match (Members::of(want), name) {
            (Some(Members::Union(u)), Some(n)) => self
                .syms
                .unions
                .get(u)
                .and_then(|vs| vs.iter().find(|v| v.name == n.text))
                .map(|v| v.fields.iter().map(|f| f.ty.clone()).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let args: Vec<Arg<'a>> = c.args().collect();
        for (i, a) in args.iter().enumerate() {
            let want = fields.get(i).cloned().unwrap_or(Ty::Unknown);
            match (a.place(), a.value()) {
                (Some(p), _) => {
                    self.place(p, false);
                }
                (None, Some(v)) => {
                    self.expr_expecting(v, &want);
                }
                _ => {}
            }
        }
    }

    /// Types an initializer: against the written type when there is one;
    /// with none, an implicit member has no expected type, D-ANNOTATION-NEEDED
    /// (03 ▸ Inference, rule 5), and the binding is Unknown.
    pub fn initializer(
        &mut self,
        keyword: &str,
        binder: Option<Name<'a>>,
        declared: Option<&Ty>,
        value: Option<Expr<'a>>,
    ) -> Ty {
        let Some(e) = value else {
            return Ty::Unknown;
        };
        match declared {
            Some(t) => self.expr_expecting(e, t),
            None if self.annotation_needed(keyword, binder, e) => Ty::Unknown,
            None => self.expr(e),
        }
    }

    /// D-ANNOTATION-NEEDED for `let`/`var` `binder` = `value` with no written
    /// type, when `value` is an implicit member (03 ▸ Inference, rule 5): no
    /// type is expected there, so the checker asks for one. The fix writes
    /// the type when exactly one enum or union has the member. True when
    /// reported.
    pub fn annotation_needed(
        &mut self,
        keyword: &str,
        binder: Option<Name<'a>>,
        value: Expr<'a>,
    ) -> bool {
        let member = match value {
            Expr::Member(m) => m,
            Expr::Call(c) => match c.callee() {
                Some(Expr::Member(m)) => m,
                _ => return false,
            },
            _ => return false,
        };
        let Some(name) = member.name() else {
            return false;
        };
        let owners = self.types_with_member(name.text);
        let binder_text = binder.map_or("x", |b| b.text);
        let value_text = value.syntax().text();
        if owners.is_empty() {
            self.report_unknown(
                &format!(".{}", name.text),
                "",
                name.token.start,
                name.token.end(),
            );
            return true;
        }
        let example = owners
            .iter()
            .map(|t| format!("{keyword} {binder_text}: {t} = {value_text}"))
            .collect::<Vec<_>>()
            .join(" or ");
        let why = format!(".{} needs an expected type", name.text);
        let (start, end) = value.syntax().range();
        let mut d = self.diagnostic(
            Code::AnnotationNeeded,
            start,
            end,
            &[("name", binder_text), ("why", &why), ("example", &example)],
        );
        if let ([only], Some(b)) = (owners.as_slice(), binder) {
            let at = b.token.end();
            d = d
                .with_fix(self.parse.span(at, at), "", format!(": {only}"))
                .expect("D-ANNOTATION-NEEDED is fixable when one type is evident");
        }
        self.out.diags.push(d);
        true
    }

    /// The enums and unions that declare a member or variant `name`, sorted.
    fn types_with_member(&self, name: &str) -> Vec<&'a str> {
        let mut out: Vec<&'a str> = self
            .syms
            .enums
            .iter()
            .filter(|(_, ms)| ms.contains(&name))
            .map(|(e, _)| *e)
            .chain(
                self.syms
                    .unions
                    .iter()
                    .filter(|(_, vs)| vs.iter().any(|v| v.name == name))
                    .map(|(u, _)| *u),
            )
            .collect();
        out.sort_unstable();
        out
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
