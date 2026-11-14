//! Optional chaining `b?.vx` and the default operator `a ?? d` (rulings ▸
//! Fifty-first round 11 to 16; project/2026-11-11-optional-chaining-design.md).
//!
//! A chain is a postfix sequence with a `?.` in it; it skips the rest of
//! the sequence when a link is none, so its type is the last member's made
//! optional, flattened (P2: `b?.target` with `target: Foe?` is `Foe?`). A
//! chain ending in a reference or a `Dir` is a storable optional; one
//! ending in any other value is the optional value D-OPTIONAL-RESULT keeps
//! from escaping (chain_misuse.rs). A `?.` or `??` on what cannot be none
//! by its type is D-NEVER-NONE here, fixable (P5); on a name the flow walk
//! narrowed, optional_never.rs says so. A pool subscript is `Kind?` (P4,
//! [`element`]).

use ldh_diag::Code;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{CoalesceExpr, Expr, FieldExpr, Name, Node, OptFieldExpr};

use crate::check::Checker;
use crate::ty::Ty;

/// `t` made optional, flattened: an optional stays as it is, and Unknown
/// stays Unknown.
pub(crate) fn optional(t: Ty) -> Ty {
    match t {
        Ty::Unknown | Ty::Optional(_) => t,
        t => Ty::Optional(Box::new(t)),
    }
}

/// What `t` is when present: an optional's inner type, or `t`.
pub(crate) fn present(t: &Ty) -> &Ty {
    match t {
        Ty::Optional(inner) => inner,
        t => t,
    }
}

/// The element of an array or ring of type `t` (or of one reached through
/// a chain): a pool's subscript is its kind made optional, since a slot
/// may be empty (rulings ▸ Fifty-first round 11; a pool is the only array
/// of references whose length is unknown, expr.rs ▸ def_value), and a
/// protocol's pool parameter's its protocol made optional, as its `first`
/// is (03 ▸ Pool parameters, Revision 143).
pub(crate) fn element(t: &Ty) -> Ty {
    match present(t) {
        Ty::Array(k, None) if matches!(**k, Ty::Kind(_) | Ty::Protocol(_)) => {
            optional((**k).clone())
        }
        Ty::Array(e, _) | Ty::Ring(e, _) => (**e).clone(),
        _ => Ty::Unknown,
    }
}

/// The type of `base[i]`, `base` (the expression) typed `t`: its element,
/// made optional when the subscript continues a chain (`b?.xs[0]`).
pub(crate) fn subscript(base: Option<Expr<'_>>, t: &Ty) -> Ty {
    let e = element(t);
    if base.is_some_and(in_chain) {
        optional(e)
    } else {
        e
    }
}

/// Whether `e` stands in a chain: a `?.` link, or a field, subscript or
/// call continuing one. A parenthesized chain ends there.
pub(crate) fn in_chain(e: Expr<'_>) -> bool {
    let mut e = e;
    loop {
        let next = match e {
            Expr::OptField(_) => return true,
            Expr::Field(f) => f.base(),
            Expr::Index(i) => i.base(),
            Expr::Call(c) => c.callee(),
            _ => None,
        };
        match next {
            Some(n) => e = n,
            None => return false,
        }
    }
}

/// The `?.` token directly in `n`, an optional link.
fn question_dot(n: Node<'_>) -> Option<(usize, usize)> {
    n.tokens()
        .find(|t| t.kind == TokenKind::QuestionDot)
        .map(|t| (t.start, t.end()))
}

impl<'a> Checker<'a, '_> {
    /// The type of the link `e`, a part of a chain, when present: its
    /// member's own type, not made optional, so a link whose own type is
    /// optional shows as one (`b?.target` is `Foe?`, and `b?.pos` a `v2`).
    fn link_of(&self, e: Expr<'a>) -> Ty {
        let recorded = |c: &Self, b: Option<Expr<'a>>| {
            b.and_then(|b| c.out.expr_types.get(&c.key(b.syntax())).cloned())
                .unwrap_or(Ty::Unknown)
        };
        match e {
            Expr::OptField(f) => match f.name() {
                Some(n) => self.member_type(present(&recorded(self, f.base())), n.text),
                None => Ty::Unknown,
            },
            Expr::Field(f) => match f.name() {
                Some(n) => self.member_type(present(&recorded(self, f.base())), n.text),
                None => Ty::Unknown,
            },
            Expr::Index(i) => element(&recorded(self, i.base())),
            _ => recorded(self, Some(e)),
        }
    }

    /// `b?.vx`: the member of the base when present, made optional. On a
    /// base that cannot be none by its type, D-NEVER-NONE, and the member
    /// as `.` would give it.
    #[inline(never)]
    pub(crate) fn opt_field(&mut self, f: OptFieldExpr<'a>) -> Ty {
        let (Some(base), Some(name)) = (f.base(), f.name()) else {
            if let Some(b) = f.base() {
                self.expr(b);
            }
            return Ty::Unknown;
        };
        let typed = self.expr(base);
        let chained = in_chain(base);
        let link = if chained { self.link_of(base) } else { typed };
        let written = base.syntax().text().trim();
        match link {
            Ty::Unknown => Ty::Unknown,
            Ty::Optional(inner) => optional(self.value_member(&inner, written, name)),
            t => {
                let fixed = format!("{written}.{}", name.text);
                self.never_skips(f.0, written, &t, &fixed);
                let m = self.value_member(&t, written, name);
                if chained { optional(m) } else { m }
            }
        }
    }

    /// D-NEVER-NONE at the `?.` in `n`, whose base `subject` is of type
    /// `t`, which has no none; `fixed` is the link written with `.`.
    pub(crate) fn never_skips(&mut self, n: Node<'a>, subject: &str, t: &Ty, fixed: &str) {
        let Some((start, end)) = question_dot(n) else {
            return;
        };
        self.never_skips_at(start, end, subject, t, fixed);
    }

    /// [`Self::never_skips`] for the `?.` at `start..end`.
    pub(crate) fn never_skips_at(
        &mut self,
        start: usize,
        end: usize,
        subject: &str,
        t: &Ty,
        fixed: &str,
    ) {
        let why = crate::conditions::value_why(t);
        let action = format!("write {fixed}");
        let d = self.diagnostic(
            Code::NeverNone,
            start,
            end,
            &[
                ("subject", subject),
                ("why", &why),
                ("test", "?."),
                ("outcome", "never skips"),
                ("action", &action),
            ],
        );
        let d = link_fix(d, self.parse.source(), start, end, |s, e| {
            self.parse.span(s, e)
        });
        self.out.diags.push(d);
    }

    /// A field `base.name` whose base stands in a chain (`b?.pos.y`): the
    /// member of the base when present, made optional. A `.` after a link
    /// whose own type is an optional reference (`b?.target.hp` with
    /// `target: Foe?`) reads through what may be none: D-OPTIONAL-UNCHECKED.
    /// A field outside a chain is [`Self::value_member`]'s.
    #[inline(never)]
    pub(crate) fn chain_member(&mut self, f: FieldExpr<'a>, base_ty: &Ty, name: Name<'a>) -> Ty {
        let written = f.base().map_or("", |b| b.syntax().text().trim());
        // A field in a chain is typed optional or Unknown (below), so a
        // field base of any other type stands in none, which is answered
        // without walking the base: each link of a plain chain walked it
        // (review rv68b, Low).
        let plain = base_ty.is_known() && !matches!(base_ty, Ty::Optional(_));
        let chained = |b: &Expr<'a>| match b {
            Expr::Field(_) if plain => false,
            _ => in_chain(*b),
        };
        let Some(base) = f.base().filter(chained) else {
            return self.value_member(base_ty, written, name);
        };
        let link = self.link_of(base);
        if name.text != "alive" {
            let (start, end) = base.syntax().range();
            let _ = self.unchecked_link(&link, start, end, written, name.text);
        }
        optional(self.value_member(present(base_ty), written, name))
    }

    /// D-OPTIONAL-UNCHECKED where `link`, written `written` at
    /// `start..end` mid-chain, is an optional reference read through with
    /// `.` to member `member`; whether it was.
    pub(crate) fn unchecked_link(
        &mut self,
        link: &Ty,
        start: usize,
        end: usize,
        written: &str,
        member: &str,
    ) -> bool {
        if !matches!(link, Ty::Optional(inner) if inner.is_actor_ref()) {
            return false;
        }
        let reason = format!("its type is {link}");
        let d = self
            .diagnostic(
                Code::OptionalUnchecked,
                start,
                end,
                &[("name", written), ("reason", &reason)],
            )
            .with_remedy(format!("chain it: {written}?.{member}"));
        self.out.diags.push(d);
        true
    }

    /// D-OPTIONAL-UNCHECKED where `base`, typed `t`, is subscripted and may
    /// be none outside a chain: a parenthesized chain ends the chain, so
    /// `(b?.xs)[0]` reads through what may be none (review rv31 F7).
    #[inline(never)]
    pub(crate) fn subscripted_optional(&mut self, base: Expr<'a>, t: &Ty) {
        if !matches!(t, Ty::Optional(_)) || in_chain(base) {
            return;
        }
        let mut inner = base;
        while let Expr::Paren(p) = inner {
            match p.inner() {
                Some(i) => inner = i,
                None => return,
            }
        }
        if !in_chain(inner) {
            return;
        }
        let written = base.syntax().text().trim();
        let chain = inner.syntax().text().trim();
        let reason = format!("its type is {t}");
        let (start, end) = base.syntax().range();
        let d = self
            .diagnostic(
                Code::OptionalUnchecked,
                start,
                end,
                &[("name", written), ("reason", &reason)],
            )
            .with_remedy(format!(
                "chain it without the parentheses: {chain}[…], or unwrap it: if let v = {chain} {{ … }}"
            ));
        self.out.diags.push(d);
    }

    /// A place's `?.name` segment after a link of type `link`, in place
    /// `text` starting at byte `place_start`: the member when present. On
    /// a link that cannot be none by its type, D-NEVER-NONE.
    #[inline(never)]
    pub(crate) fn place_link(
        &mut self,
        link: Ty,
        f: Name<'a>,
        text: &str,
        place_start: usize,
    ) -> Ty {
        match link {
            Ty::Unknown => Ty::Unknown,
            Ty::Optional(inner) => self.checked_member(&inner, f),
            t => {
                let before = text.get(..f.token.start - place_start).unwrap_or("");
                if let Some(at) = before.rfind("?.") {
                    let subject = before[..at].trim();
                    let fixed = format!("{subject}.{}", f.text);
                    let start = place_start + at;
                    self.never_skips_at(start, start + 2, subject, &t, &fixed);
                }
                self.checked_member(&t, f)
            }
        }
    }

    /// A place's `.name` segment after a link of type `link` reached
    /// through a chain: D-OPTIONAL-UNCHECKED when that link is an optional
    /// reference (`b?.target.hp = 1`); whether it was.
    #[inline(never)]
    pub(crate) fn place_mid_chain(
        &mut self,
        link: &Ty,
        f: Name<'a>,
        text: &str,
        place_start: usize,
    ) -> bool {
        if f.text == "alive" {
            return false;
        }
        let before = text.get(..f.token.start - place_start).unwrap_or("");
        let written = before.trim_end().trim_end_matches('.').trim_end();
        let end = place_start + written.len();
        self.unchecked_link(link, place_start, end, written, f.text)
    }

    /// `a ?? d` (rulings ▸ Fifty-first round 14 and 15): `a`'s value type
    /// when `d` is not optional, an optional when it is (fallbacks chain);
    /// `d` is typed against that value type, so a literal is held to it and
    /// a reference must be of the same kind. On an `a` that cannot be none
    /// by its type, D-NEVER-NONE, fixable by dropping `?? d` (P5).
    #[inline(never)]
    pub(crate) fn coalesce(&mut self, c: CoalesceExpr<'a>) -> Ty {
        let l = c.lhs().map_or(Ty::Unknown, |e| self.expr(e));
        let Some(rhs) = c.rhs() else {
            return present(&l).clone();
        };
        let lhs_text = c.lhs().map_or("", |e| e.syntax().text().trim());
        match l {
            Ty::Unknown => {
                self.expr(rhs);
                Ty::Unknown
            }
            Ty::Optional(inner) => {
                let r = self.expr_expecting(rhs, &inner);
                let fallback = present(&r).clone();
                if fallback.is_known() {
                    self.value_into(&inner, &fallback, rhs);
                }
                if optional_default(&r, rhs) {
                    Ty::Optional(inner)
                } else {
                    *inner
                }
            }
            t => {
                self.expr_expecting(rhs, &t);
                self.default_never_used(c, lhs_text, &t);
                t
            }
        }
    }

    /// D-NEVER-NONE at `a ?? d`'s `??`, `a` (written `subject`) being of
    /// type `t`, which has no none; the fix deletes ` ?? d`.
    #[inline(never)]
    fn default_never_used(&mut self, c: CoalesceExpr<'a>, subject: &str, t: &Ty) {
        let why = crate::conditions::value_why(t);
        if let Some(d) = self.never_used(c, subject, &why) {
            self.out.diags.push(d);
        }
    }

    /// D-NEVER-NONE at `a ?? d`'s `??`, `a` (written `subject`) never none
    /// for `why`, with its fix; None for a `??` with a part missing.
    pub(crate) fn never_used(
        &self,
        c: CoalesceExpr<'_>,
        subject: &str,
        why: &str,
    ) -> Option<ldh_diag::Diagnostic> {
        never_used_diagnostic(
            c,
            subject,
            why,
            |code, s, e, args| self.diagnostic(code, s, e, args),
            |s, e| self.parse.span(s, e),
        )
    }
}

/// Whether `a ?? d`'s default `d`, of type `r`, is optional, so the whole
/// is: an optional, or `none` itself, which types Unknown here (review
/// rv63 F7: `n = h?.hp ?? none` stored what may be none).
fn optional_default(r: &Ty, d: Expr<'_>) -> bool {
    matches!(r, Ty::Optional(_)) || crate::mismatch::is_none(crate::operand_ifs::unparen(d))
}

/// `d`, a D-NEVER-NONE at the `?.` at `start..end` of `source`, with the
/// fix that writes `.` for it: from the end of the base, so a space before
/// the `?.` goes too, since `b .hp` would start an implicit member (review
/// rv31 F2). `span` makes a span of the file.
pub(crate) fn link_fix(
    d: ldh_diag::Diagnostic,
    source: &str,
    start: usize,
    end: usize,
    span: impl Fn(usize, usize) -> ldh_diag::Span,
) -> ldh_diag::Diagnostic {
    let from = source[..start].trim_end_matches([' ', '\t']).len();
    let old = &source[from..end];
    d.with_fix(span(from, end), old, ".")
        .expect("D-NEVER-NONE is fixable at a ?.")
}

/// D-NEVER-NONE for `a ?? d` whose `a`, written `subject`, is never none
/// for `why`, built by `diagnostic` and fixed over the span `span` makes:
/// shared by the checker and the flow walk (optional_never.rs).
pub(crate) fn never_used_diagnostic(
    c: CoalesceExpr<'_>,
    subject: &str,
    why: &str,
    diagnostic: impl Fn(Code, usize, usize, &[(&str, &str)]) -> ldh_diag::Diagnostic,
    span: impl Fn(usize, usize) -> ldh_diag::Span,
) -> Option<ldh_diag::Diagnostic> {
    let (lhs, rhs, op) = (c.lhs()?, c.rhs()?, c.op_token()?);
    let rhs_text = rhs.syntax().text().trim();
    let test = format!("?? {rhs_text}");
    let action = format!("drop ?? {rhs_text}");
    let d = diagnostic(
        Code::NeverNone,
        op.start,
        op.end(),
        &[
            ("subject", subject),
            ("why", why),
            ("test", &test),
            ("outcome", "is never used"),
            ("action", &action),
        ],
    );
    let (from, to) = (lhs.syntax().range().1, rhs.syntax().range().1);
    let old = c.0.source.get(from..to)?;
    d.with_fix(span(from, to), old, "").ok()
}
