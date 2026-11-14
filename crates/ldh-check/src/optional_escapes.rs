//! D-OPTIONAL-UNCHECKED where an optional reference is passed or stored
//! where a plain reference is expected (`hurt(bs[0])`, `hurt(c)` with `c:
//! Ball?`; rulings ▸ Seventy-eighth round 2): a pool's subscript, a chain,
//! a call or a `??` reported here; a named one recorded for the flow walk,
//! which knows where it is unwrapped (optional_judge.rs ▸ of_passed).
//! Split from chain_misuse.rs.

use ldh_diag::Code;
use ldh_syntax::ast::Expr;

use crate::check::Checker;
use crate::program::Resolution;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// D-OPTIONAL-UNCHECKED where `e`, typed `got`, an optional reference
    /// of `want`'s kind, stands where `want`, a plain reference, is
    /// expected; whether it was. A pool's subscript, a chain ending in a
    /// reference, a call or a `??` (`hurt(bs[0])`, `var k: Foe =
    /// b?.target`, `hurt(pick())`) may be none and never narrows (the
    /// optional-chaining design ▸ P4 and P6; review rv31 F4), so it is
    /// reported here; an `if` is judged at each value; a named optional is
    /// recorded for the flow walk, which knows where it is unwrapped
    /// (rulings ▸ Seventy-eighth round 2).
    #[inline(never)]
    pub(crate) fn optional_reference_escapes(&mut self, want: &Ty, got: &Ty, e: Expr<'a>) -> bool {
        let plain = matches!(want, Ty::Kind(_) | Ty::Protocol(_));
        let inner = crate::operand_ifs::unparen(e);
        // An `if`'s values, each where `want` is expected, as the
        // elaborator types them (`hurt(if t { c } else { d })`).
        if let (true, Expr::If(i)) = (plain, inner) {
            let mut any = false;
            for v in [i.then_value(), i.else_value()].into_iter().flatten() {
                let t = self.out.expr_types.get(&self.key(v.syntax())).cloned();
                any |= self.optional_reference_escapes(want, &t.unwrap_or(Ty::Unknown), v);
            }
            return any;
        }
        if plain && *got == Ty::Unknown {
            return self.unwrapped_field_passed(want, inner);
        }
        if !plain || !matches!(got, Ty::Optional(inner) if inner.is_actor_ref()) {
            return false;
        }
        if self.named_optional_passed(want, got, inner) {
            return true;
        }
        if matches!(inner, Expr::Name(_) | Expr::Field(_))
            && !crate::optional_chain::in_chain(inner)
        {
            return false;
        }
        let text = e.syntax().text().trim();
        let reason = format!("its type is {got}");
        let initial = match crate::optional_chain::present(got) {
            Ty::Kind(k) | Ty::Protocol(k) => k
                .chars()
                .next()
                .map_or("a".into(), |c| c.to_lowercase().to_string()),
            _ => "a".into(),
        };
        let (start, end) = e.syntax().range();
        // Fresh in the item, so following it shadows nothing (review rv64b
        // F8: `hurt(b.mate?.mate)` named `if let b = …` beside a `b`).
        let binder = self.taken.at(self.parse, self.file, start).fresh(&initial);
        let d = self
            .diagnostic(
                Code::OptionalUnchecked,
                start,
                end,
                &[("name", text), ("reason", &reason)],
            )
            .with_remedy(format!("unwrap it: if let {binder} = {text} {{ … }}"));
        self.out.diags.push(d);
        true
    }

    /// Records `e`, a named optional reference of type `got` where `want`
    /// is expected, for the flow walk to judge, which knows whether it is
    /// unwrapped there (rulings ▸ Seventy-eighth round 2: `hurt(c)` with `c:
    /// Ball?`); whether it was one. A local, a parameter, a field or a
    /// top-level `var`; one of another kind than `want` is a mismatch.
    fn named_optional_passed(&mut self, want: &Ty, got: &Ty, e: Expr<'a>) -> bool {
        let fits = self.passes_as(want, got);
        let named = match e {
            Expr::Name(_) => matches!(
                self.out.resolutions.get(&self.key(e.syntax())),
                Some(
                    Resolution::Local
                        | Resolution::Param
                        | Resolution::OwnerField
                        | Resolution::ActorField
                        | Resolution::Item(crate::symbols::Def::Var)
                )
            ),
            Expr::Field(_) => true,
            _ => false,
        };
        if !(fits && named) {
            return false;
        }
        let key = self.key(e.syntax());
        self.out.optional_passed.insert(key);
        true
    }

    /// [`Self::named_optional_passed`] for a field chain read through a
    /// local or parameter of an optional reference type (`b.mate`,
    /// `f.u.mate`, `(b).mate`), which this checker types as the optional
    /// even where `if let b` unwraps it, so the chain is Unknown here
    /// (project/gotchas.md): the last field's own type, read through the
    /// name's reference (optional_judge.rs ▸ unwrapped_chain). The flow walk
    /// judges it only where the name is unwrapped (optional_judge.rs ▸
    /// of_passed), as the elaborator does.
    fn unwrapped_field_passed(&mut self, want: &Ty, e: Expr<'a>) -> bool {
        if !matches!(e, Expr::Field(_) | Expr::Index(_)) {
            return false;
        }
        let facts = (
            &self.out.expr_types,
            &self.out.resolutions,
            self.syms,
            crate::unwrapped_chain::Links::Untyped,
        );
        let Some((member, _)) = crate::optional_judge::unwrapped_chain(facts, self.file, e) else {
            return false;
        };
        // An element (`f.ms[0]`) is recorded as a field's path is; the
        // flow walk words it as a subscript (review rv68b F2).
        if let Expr::Index(_) = e {
            if !self.passes_as(want, &member) {
                return false;
            }
            let key = self.key(e.syntax());
            self.out.optional_passed.insert(key);
            return true;
        }
        self.named_optional_passed(want, &member, e)
    }

    /// Whether an optional reference of type `got`, unwrapped, is a `want`.
    fn passes_as(&self, want: &Ty, got: &Ty) -> bool {
        match (want, crate::optional_chain::present(got)) {
            (w, g) if w == g => true,
            (Ty::Protocol(p), Ty::Kind(k)) => {
                p == "Actor"
                    || self
                        .syms
                        .kinds
                        .get(k.as_str())
                        .is_some_and(|s| s.conforms.contains(&p.as_str()))
            }
            (Ty::Protocol(p), Ty::Protocol(_)) => p == "Actor",
            _ => false,
        }
    }
}
