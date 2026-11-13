//! D-ANNOTATION-NEEDED (03 ▸ Inference, rule 5; rulings ▸ Twenty-fifth round
//! 5): an implicit member, `.down`, where nothing gives it an expected type.
//! The checker asks for the type rather than search for one. Its fix, when
//! exactly one enum or union declares the member, writes the type on the
//! binding (`let d: Dir = .down`) or, inside an expression, qualifies the
//! member (`Dir.down as u8`). A member no type declares is D-UNKNOWN-NAME.

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, ImplicitMember, Name};

use crate::check::Checker;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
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
        let t = self.initializer_type(keyword, binder, declared, value);
        self.pool_kept(keyword, binder, declared.unwrap_or(&t), value);
        t
    }

    /// D-POOL-TYPE-PLACE where a `let` or `var` keeps a pool, by its type
    /// `ty` or, for a list literal the checker left untyped, by its
    /// elements' (`let a = [into, into]`; review rv61 F4). Out of line, so
    /// `initializer`'s frame, under its value's walk, stays as it was.
    #[inline(never)]
    fn pool_kept(
        &mut self,
        keyword: &str,
        binder: Option<Name<'a>>,
        ty: &Ty,
        value: Option<Expr<'a>>,
    ) {
        let listed = match (ty, value) {
            (Ty::Unknown, Some(e)) => self.list_by_elements(e),
            _ => None,
        };
        self.pool_local(keyword, binder, listed.as_ref().unwrap_or(ty));
    }

    fn initializer_type(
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
    /// type, when `value` is an implicit member, parenthesized or not: no
    /// type is expected there, so the checker asks for one. The fix writes
    /// the type when exactly one enum or union has the member. True when
    /// reported.
    pub fn annotation_needed(
        &mut self,
        keyword: &str,
        binder: Option<Name<'a>>,
        value: Expr<'a>,
    ) -> bool {
        if self.tuple_needs_annotation(keyword, binder, value) {
            return true;
        }
        let Some(name) = whole_member(value).and_then(|m| m.name()) else {
            return false;
        };
        let owners = self.types_with_member(name.text);
        if owners.is_empty() {
            self.member_nobody_declares(name);
            return true;
        }
        let binder_text = binder.map_or("x", |b| b.text);
        let value_text = value.syntax().text();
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
                .expect("D-ANNOTATION-NEEDED is fixable when one type declares the member");
        }
        self.out.diags.push(d);
        true
    }

    /// An implicit member reached with no expected type anywhere but a
    /// binding's whole initializer (`.down as u8`, `.down + 1`): Unknown,
    /// after D-ANNOTATION-NEEDED, whose fix qualifies it when exactly one
    /// type declares it, or D-UNKNOWN-NAME when none does.
    pub fn member_without_type(&mut self, m: ImplicitMember<'a>) -> Ty {
        let Some(name) = m.name() else {
            return Ty::Unknown;
        };
        let owners = self.types_with_member(name.text);
        if owners.is_empty() {
            self.member_nobody_declares(name);
            return Ty::Unknown;
        }
        let written = format!(".{}", name.text);
        let example = owners
            .iter()
            .map(|t| format!("{t}{written}"))
            .collect::<Vec<_>>()
            .join(" or ");
        let (start, end) = m.syntax().range();
        let mut d = self.diagnostic(
            Code::AnnotationNeeded,
            start,
            end,
            &[
                ("name", &written),
                ("why", "nothing here expects a type"),
                ("example", &example),
            ],
        );
        if let [only] = owners.as_slice() {
            // `return.angry` may touch a keyword, which the type must not
            // glue onto (`returnMood.angry`).
            let touches_word = self.parse.source()[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let insert = if touches_word {
                format!(" {only}")
            } else {
                (*only).to_owned()
            };
            d = d
                .with_fix(self.parse.span(start, start), "", insert)
                .expect("D-ANNOTATION-NEEDED is fixable when one type declares the member");
        }
        self.out.diags.push(d);
        Ty::Unknown
    }

    /// D-UNKNOWN-NAME for `.name` when no enum or union declares it.
    fn member_nobody_declares(&mut self, name: Name<'a>) {
        self.report_unknown(
            &format!(".{}", name.text),
            "",
            name.token.start,
            name.token.end(),
        );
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
}

/// The implicit member `e` is, called or not, inside any parentheses:
/// `.down`, `(.down)`, `.Fight(target: 1)`.
fn whole_member(e: Expr<'_>) -> Option<ImplicitMember<'_>> {
    let mut e = e;
    loop {
        match e {
            Expr::Paren(p) => e = p.inner()?,
            Expr::Member(m) => return Some(m),
            Expr::Call(c) => match c.callee() {
                Some(Expr::Member(m)) => return Some(m),
                _ => return None,
            },
            _ => return None,
        }
    }
}
