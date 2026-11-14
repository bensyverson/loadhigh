//! When a literal-only local (literal_locals.rs) must be annotated after
//! all, and `&x` as a write to one (rulings ▸ Forty-eighth round 1 and 19).
//! Round 24's case, a step that fit only because its row stopped at 32
//! bits, cannot arise under the hard line, where no step widens (rulings ▸
//! Fifty-second round 1; 03 ▸ Inference, Revision 85).
//!
//! - **A use before the widening write** (question 211): a local read
//!   before the write that gives it a wider type than the read saw is
//!   D-ANNOTATION-NEEDED at its declaration. Source order is the test, so
//!   `loop { n = c; c = w; wait 1 }` is refused though the use comes after
//!   the write on the second pass, and nothing walks the body twice.
//! - **`&x` against `inout x: T`** (question 210) promotes the local as an
//!   assignment of a `T` does.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, Expr, Name, Place};

use crate::check::Checker;
use crate::symbols::FieldSig;
use crate::ty::Ty;

/// Where a literal-only local is declared, for D-ANNOTATION-NEEDED and
/// W-WIDENED-LOCAL there.
#[derive(Debug)]
pub(crate) struct DeclSite {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) name: String,
    /// `var k`, the example's head.
    pub(crate) head: String,
    /// The initializer as written.
    pub(crate) value: String,
    /// The type its literals alone give it.
    pub(crate) own: Ty,
    /// Where in the diagnostics its W-WIDENED-LOCAL stands, once reported
    /// (widen_warning.rs), or the D-ANNOTATION-NEEDED that took its place.
    pub(crate) warned: Cell<Option<usize>>,
    /// D-ANNOTATION-NEEDED's reason, once reported: a later write that
    /// widens the local again rewrites that diagnostic's example, so it
    /// names the type every write needs (review rv28 F11).
    pub(crate) needed: RefCell<Option<String>>,
}

impl DeclSite {
    /// Whether the local's D-ANNOTATION-NEEDED is reported.
    pub(crate) fn is_needed(&self) -> bool {
        self.needed.borrow().is_some()
    }
}

impl DeclSite {
    pub(crate) fn new(keyword: &str, name: Name<'_>, value: Expr<'_>, own: Ty) -> Rc<DeclSite> {
        Rc::new(DeclSite {
            start: name.token.start,
            end: name.token.end(),
            name: name.text.to_owned(),
            head: format!("{keyword} {}", name.text),
            value: value.syntax().text().trim().to_owned(),
            own,
            warned: Cell::new(None),
            needed: RefCell::new(None),
        })
    }
}

/// A write that promotes a literal-only local, as its message names it.
#[derive(Clone, Copy)]
pub(crate) enum Widening<'s> {
    /// `c = w`, as written.
    Assign(&'s str),
    /// `&c` passed to the named callable.
    Ref(&'s str),
}

impl Widening<'_> {
    /// The write as W-WIDENED-LOCAL names it, its local named `n`.
    pub(crate) fn cause(self, n: &str) -> String {
        match self {
            Widening::Assign(text) => text.to_owned(),
            Widening::Ref(callee) => format!("passing &{n} to {callee}"),
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// Notes a read of the literal-only local `name`, which a later write
    /// that widens it turns into D-ANNOTATION-NEEDED (question 211).
    #[inline(never)]
    pub(crate) fn literal_local_read(&mut self, name: &str) {
        if let Some(p) = self.local_mut(name).and_then(|l| l.literal.as_deref_mut()) {
            p.read = true;
        }
    }

    /// Types `value`, assigned to `place` of type `target`. Where `place`
    /// is a literal-only local the walk has not typed yet, the value reads
    /// it as its literals' type, so `c = c + w` is typed, and the write
    /// that widens it from there is judged as a read before the widening
    /// write (rulings ▸ Forty-eighth round 19; review rv26 F4): untyped,
    /// `c + w` was untyped too and `c` stayed so, silently.
    #[inline(never)]
    pub(crate) fn assigned_value(&mut self, place: Place<'a>, value: Expr<'a>, target: &Ty) -> Ty {
        let Some((name, lit)) = self.untyped_literal_local(place) else {
            return self.expr_expecting(value, target);
        };
        self.retype_local(name, lit);
        let v = self.expr_expecting(value, target);
        self.retype_local(name, Ty::Unknown);
        v
    }

    /// Where `place` is a literal-only local the walk has not typed yet: its
    /// name and its literals' type. A compound assignment to one is judged
    /// in that type, exactly as its plain form (03 ▸ Inference, Revision 89;
    /// review rv36 F2: `var k = 1.5; k += 200` checked clean where `k = k +
    /// 200` was D-LITERAL-RANGE).
    pub(crate) fn untyped_literal_local(&self, place: Place<'a>) -> Option<(&'a str, Ty)> {
        match (place.segments().is_empty(), place.base()) {
            (true, Some(b)) => self
                .local(b.text)
                .filter(|l| !l.ty.is_known())
                .and_then(|l| l.literal.as_deref())
                .map(|p| (b.text, p.ty.clone())),
            _ => None,
        }
    }

    /// `target`, a compound assignment's place's type, as its literals'
    /// type where it is an untyped literal-only local
    /// ([`Self::untyped_literal_local`]).
    pub(crate) fn compound_literal_target(&self, place: Place<'a>, target: &mut Ty) {
        if !target.is_known()
            && let Some((_, lit)) = self.untyped_literal_local(place)
        {
            *target = lit;
        }
    }

    fn retype_local(&mut self, name: &str, ty: Ty) {
        if let Some(l) = self.local_mut(name) {
            l.ty = ty;
        }
    }

    /// D-ANNOTATION-NEEDED at `site`: its local, read before `write`, is
    /// made `ty` there.
    #[inline(never)]
    pub(crate) fn used_before_widening(&mut self, site: &DeclSite, write: Widening<'_>, ty: &Ty) {
        let n = &site.name;
        let why = match write {
            Widening::Assign(text) => format!("{n} is used before {text} makes it {ty}"),
            Widening::Ref(callee) => {
                format!("{n} is used before passing &{n} to {callee} makes it {ty}")
            }
        };
        let d = self.needed_at_site(site, &why, ty);
        // The error takes the place of a warning the local drew before.
        self.place_widening(site, d);
        site.needed.replace(Some(why));
    }

    /// D-ANNOTATION-NEEDED at `site` for `why`, its example typed `ty`.
    fn needed_at_site(&self, site: &DeclSite, why: &str, ty: &Ty) -> ldh_diag::Diagnostic {
        let example = format!("{}: {ty} = {}", site.head, site.value);
        self.diagnostic(
            Code::AnnotationNeeded,
            site.start,
            site.end,
            &[("name", &site.name), ("why", why), ("example", &example)],
        )
    }

    /// The local at `site`, whose D-ANNOTATION-NEEDED is reported, made
    /// `ty` by a later write: the diagnostic's example names `ty`, so it
    /// checks once written (review rv28 F11), and no second one is drawn.
    #[inline(never)]
    pub(crate) fn annotation_retyped(&mut self, site: &DeclSite, ty: &Ty) {
        let Some(why) = site.needed.borrow().clone() else {
            return;
        };
        let d = self.needed_at_site(site, &why, ty);
        let at = site.warned.get().filter(|&i| {
            self.out
                .diags
                .get(i)
                .is_some_and(|e| e.code == Code::AnnotationNeeded && e.primary == d.primary)
        });
        if let Some(i) = at {
            self.out.diags[i] = d;
        }
    }

    /// Types `args[i]`, an `&x` argument of a call to `callee` whose
    /// parameters are `params`, as the place an assignment writes, and
    /// promotes a literal-only `x` against an `inout x: T` as an assignment
    /// of a `T` does (question 210). Out of line, with no more arguments
    /// than the call needs: `typed_args` is on the nested-call recursion
    /// (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn ref_argument(
        &mut self,
        callee: &str,
        params: Option<&[FieldSig<'a>]>,
        args: &[Arg<'a>],
        i: usize,
    ) -> Ty {
        let Some(p) = args[i].place() else {
            return Ty::Unknown;
        };
        // `&x` lends x to be written, so x must be writable, as an
        // assignment's place must.
        let ty = self.place(p, true);
        // The callee reads what it is lent.
        self.register_place_read(p);
        if self.lent_through_chain(p) {
            return Ty::Unknown;
        }
        let param = params
            .and_then(|ps| crate::arg_binding::param_for(ps, args, i))
            .map(|(_, p)| p);
        if let Some(param) = param.filter(|p| p.marked) {
            let mut target = ty.clone();
            self.promote_by_assignment(p, &param.ty, &mut target, Widening::Ref(callee));
        }
        ty
    }
}
