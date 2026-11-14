//! A chain's links by their own types (03 ▸ Optional references; rulings
//! ▸ Fifty-first round 11 to 16), with the wording of the walk's checks
//! there (optional_chain.rs, whose typing was deleted; question 428 (c)).
//! A link's value in a chain is optional whatever its member's type, so
//! these read the member's own type: `?.` after `b?.pos`, a `v2`, never
//! skips (D-NEVER-NONE); `.` after `b?.target`, a `Foe?`, reads through
//! what may be none (D-OPTIONAL-UNCHECKED); and a parenthesized chain,
//! which ends the chain, subscripted reads through what may be none.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Span, Type};

use super::super::tree::{Expr, ExprKind, Ident};
use super::{Elab, Reported};

impl<'a> Elab<'a, '_> {
    /// The own type of link `base`, typed `e`, which stands in a chain: its
    /// member's type before the chain made it optional. None where the
    /// link is no member (`b?.xs[0]`) or its member is not found.
    pub(super) fn link_type(&self, base: &Expr<'a>, e: &Typed) -> Option<Type> {
        let name = match &base.kind {
            ExprKind::OptField(_, f) | ExprKind::Field(_, f) => f.text,
            _ => return None,
        };
        let (TKind::OptField { base: owner, .. } | TKind::Field { base: owner, .. }) = &e.kind
        else {
            return None;
        };
        let recv = match &owner.ty {
            Type::Optional(t) => t,
            t => t,
        };
        self.decls.field(recv, name)?.ty
    }

    /// D-OPTIONAL-UNCHECKED where link `base`, typed `e`, read through with
    /// `.` to member `f` mid-chain, is an optional reference by its own
    /// type (`b?.target.hp`, `target: Foe?`); its fix chains it. Reported
    /// beside the read, which goes on as the chain's.
    #[inline(never)]
    pub(super) fn unchecked_link(&mut self, base: &Expr<'a>, e: &Typed, f: Ident<'a>) {
        if f.text == "alive" {
            return;
        }
        let Some(own) = self.link_type(base, e) else {
            return;
        };
        if !matches!(&own, Type::Optional(inner) if matches!(**inner, Type::Kind(_) | Type::Protocol(_)))
        {
            return;
        }
        let written = self.text(base.origin);
        let reason = format!("its type is {}", self.decls.old(&own));
        let d = self
            .catalog(
                Code::OptionalUnchecked,
                base.origin,
                &[("name", written), ("reason", &reason)],
            )
            .with_remedy(format!("chain it: {written}?.{}", f.text));
        self.report_kept(d);
    }

    /// D-OPTIONAL-UNCHECKED where `base`, typed `e`, a parenthesized chain
    /// whose value is optional, is subscripted: the parentheses end the
    /// chain, so `(b?.xs)[0]` reads through what may be none (review rv31
    /// F7). None where `base` is no such chain.
    #[inline(never)]
    pub(super) fn subscripted_optional(
        &mut self,
        whole: Origin,
        base: &Expr<'a>,
        e: &Typed,
    ) -> Option<Reported> {
        if !matches!(e.ty, Type::Optional(_))
            || self.chained_at(whole, base)
            || !self.in_chain(base)
        {
            return None;
        }
        let written = self.text(self.parenthesized_origin(base.origin));
        let chain = self.text(base.origin);
        let reason = format!("its type is {}", self.decls.old(&e.ty));
        let d = self
            .catalog(
                Code::OptionalUnchecked,
                self.parenthesized_origin(base.origin),
                &[("name", written), ("reason", &reason)],
            )
            .with_remedy(format!(
                "chain it without the parentheses: {chain}[…], or unwrap it: if let v = {chain} {{ … }}"
            ));
        Some(self.report_kept(d))
    }

    /// D-NEVER-NONE at the `?.` of chain write `value?.m = …` (`origin`),
    /// `value` of type `t`, which is no optional: the place's `?.` never
    /// skips, fixed by writing `.`. None where the source shows no `?.`
    /// and member after `value`.
    #[inline(never)]
    pub(super) fn chain_write_never_skips(
        &mut self,
        value: &Expr<'a>,
        t: &Type,
        origin: Origin,
    ) -> Option<Reported> {
        let file = value.origin.file.0 as usize;
        let src = self.files.get(file)?.source();
        let from = value.origin.span.end as usize;
        let rest = src.get(from..)?;
        let q = rest.find("?.")?;
        if !rest[..q].trim().is_empty() {
            return None;
        }
        let after = from + q + 2;
        let tail = &src[after..];
        let skip = tail.len() - tail.trim_start().len();
        let start = after + skip;
        let len = src[start..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(src.len() - start);
        if len == 0 {
            return None;
        }
        let f = Ident {
            text: &src[start..start + len],
            span: ldh_ir::ast::Span {
                start: start as u32,
                end: (start + len) as u32,
            },
        };
        self.never_skips(origin, value, f, t)
    }

    /// D-NEVER-NONE at `base?.f` where `base`, typed `e`, is a chain's
    /// link whose member's own type cannot be none (`b?.pos?.y`): in a
    /// chain the link's value is optional whatever that type.
    pub(super) fn link_never_skips(
        &mut self,
        origin: Origin,
        base: &Expr<'a>,
        f: Ident<'a>,
        e: &Typed,
    ) {
        if !self.chained_at(origin, base) {
            return;
        }
        if let Some(t) = self
            .link_type(base, e)
            .filter(|t| !matches!(t, Type::Optional(_)))
        {
            let _ = self.never_skips(origin, base, f, &t);
        }
    }

    /// D-NEVER-NONE at the `?.` between `base` and `f`, `base` being of
    /// type `t`, which has no none; the fix writes `.`.
    pub(super) fn never_skips(
        &mut self,
        origin: Origin,
        base: &Expr<'a>,
        f: Ident<'a>,
        t: &Type,
    ) -> Option<Reported> {
        let src = self.files[origin.file.0 as usize].source();
        let (from, to) = (base.origin.span.end as usize, f.span.start as usize);
        let q = src.get(from..to).and_then(|s| s.find("?."))?;
        let start = from + q;
        let subject = self.text(base.origin);
        let why = crate::conditions::value_why(&self.decls.old(t));
        let action = format!("write {subject}.{}", f.text);
        let at = Origin {
            span: Span {
                start: start as u32,
                end: start as u32 + 2,
            },
            ..origin
        };
        let d = self.catalog(
            Code::NeverNone,
            at,
            &[
                ("subject", subject),
                ("why", &why),
                ("test", "?."),
                ("outcome", "never skips"),
                ("action", &action),
            ],
        );
        let file = origin.file.0;
        let d = crate::optional_chain::link_fix(d, src, start, start + 2, |s, e| {
            self.files[file as usize].span(s, e)
        });
        Some(self.report_kept(d))
    }
}
