//! When a literal-only local (literal_locals.rs) must be annotated after
//! all, and `&x` as a write to one (rulings ▸ Forty-eighth round 1, 19 and
//! 24):
//!
//! - **A type the cap makes fit**: a step whose every try widens past the
//!   local, until a 32-bit try holds it only because its row has no wider
//!   type (`var k = 1; k = k * 2` came out a `u32`), is D-ANNOTATION-NEEDED.
//!   The remedy writes the literal's own type and the step as a compound
//!   assignment, which computes in the place's type (`var k: u8 = 1`, `k *=
//!   2`), or, where no compound assignment writes the step, the type it
//!   would have had.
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
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, BinOp, Expr, Name, Node, Place};

use crate::binary::arith_of;
use crate::check::Checker;
use crate::symbols::FieldSig;
use crate::ty::{Ty, capped};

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

/// `name = e` written as a compound assignment, `name op= rest`, where `e`
/// is `name op rest`, or `rest op name` for an operator whose sides may
/// swap; None where no compound assignment writes it.
fn compound(e: Expr<'_>, name: &str) -> Option<String> {
    let Expr::Binary(b) = e else { return None };
    let op = b.op()?;
    arith_of(op)?;
    let commutes = matches!(
        op,
        BinOp::Add
            | BinOp::WrapAdd
            | BinOp::Mul
            | BinOp::WrapMul
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
    );
    let is_name = |e: Option<Expr<'_>>| matches!(e, Some(Expr::Name(n)) if n.name().is_some_and(|n| n.text == name));
    let rest = if is_name(b.lhs()) {
        b.rhs()?
    } else if commutes && is_name(b.rhs()) {
        b.lhs()?
    } else {
        return None;
    };
    let op_text = b.op_token()?.text(b.0.source);
    Some(format!(
        "{name} = {} as {name} {op_text}= {}",
        e.syntax().text().trim(),
        rest.syntax().text().trim()
    ))
}

impl<'a> Checker<'a, '_> {
    /// Whether some operation in `steps`, as last typed, holds its values
    /// only by the cap (ty.rs ▸ capped): read from the types the try just
    /// recorded, one pass over each step's nodes.
    pub(crate) fn steps_capped(&self, steps: &[Expr<'a>]) -> bool {
        let ty_of = |e: Option<Expr<'a>>| {
            e.and_then(|e| self.out.expr_types.get(&self.key(e.syntax())))
                .cloned()
                .unwrap_or(Ty::Unknown)
        };
        let mut stack: Vec<Node<'a>> = steps.iter().map(|e| e.syntax()).collect();
        while let Some(n) = stack.pop() {
            stack.extend(n.children());
            if n.kind() != NodeKind::BinExpr {
                continue;
            }
            let Some(Expr::Binary(b)) = Expr::cast(n) else {
                continue;
            };
            let Some(op) = b.op().and_then(arith_of) else {
                continue;
            };
            if capped(op, &ty_of(b.lhs()), &ty_of(b.rhs())) {
                return true;
            }
        }
        false
    }

    /// D-ANNOTATION-NEEDED at the local `name` declares, whose steps fit
    /// `capped` only by the cap; `lit` is its literals' own type. The
    /// remedy is this rule's own wording, kept here apart from the
    /// catalog's (question 230's case is another agent's to word).
    #[inline(never)]
    pub(crate) fn capped_need_annotation(
        &mut self,
        keyword: &str,
        name: Option<Name<'a>>,
        value: Option<Expr<'a>>,
        lit: &Ty,
        capped: &Ty,
    ) {
        let (Some(name), Some(value)) = (name, value) else {
            return;
        };
        let steps = match self.literal_writes.as_deref() {
            Some(w) => w.steps(name.token.start).to_vec(),
            None => return,
        };
        let Some(first) = steps.first() else { return };
        let why = format!(
            "{n} = {} widens {n} at every width, and {capped} holds it only because no type is wider",
            first.syntax().text().trim(),
            n = name.text,
        );
        let head = format!("{keyword} {}", name.text);
        let value_text = value.syntax().text().trim();
        let rewrites: Option<Vec<String>> = steps.iter().map(|e| compound(*e, name.text)).collect();
        let example = match rewrites {
            Some(r) => format!("{head}: {lit} = {value_text}, and write {}", r.join(", ")),
            None => format!("{head}: {capped} = {value_text}"),
        };
        let start = name.token.start;
        self.report(
            Code::AnnotationNeeded,
            start,
            start + name.text.len(),
            &[("name", name.text), ("why", &why), ("example", &example)],
        );
    }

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
        let untyped = match (place.segments().is_empty(), place.base()) {
            (true, Some(b)) => self
                .local(b.text)
                .filter(|l| !l.ty.is_known())
                .and_then(|l| l.literal.as_deref())
                .map(|p| (b.text, p.ty.clone())),
            _ => None,
        };
        let Some((name, lit)) = untyped else {
            return self.expr_expecting(value, target);
        };
        self.retype_local(name, lit);
        let v = self.expr_expecting(value, target);
        self.retype_local(name, Ty::Unknown);
        v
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

    /// Whether `p` is a literal-only local whose D-ANNOTATION-NEEDED is
    /// reported: what its type then refuses is that one mistake.
    fn annotation_pending(&self, p: Place<'a>) -> bool {
        let local = match (p.segments().is_empty(), p.base()) {
            (true, Some(b)) => self.local(b.text),
            _ => None,
        };
        local
            .and_then(|l| l.literal.as_deref())
            .and_then(|lit| lit.decl.as_deref())
            .is_some_and(DeclSite::is_needed)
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
        if self.lent_through_chain(callee, args.len(), p) {
            return Ty::Unknown;
        }
        let param = params
            .and_then(|ps| crate::arg_binding::param_for(ps, args, i))
            .map(|(_, p)| p);
        if let Some(param) = param.filter(|p| p.marked) {
            let mut target = ty.clone();
            self.promote_by_assignment(p, &param.ty, &mut target, Widening::Ref(callee));
            self.inout_mismatch(callee, param, p, &target);
        }
        ty
    }

    /// D-TYPE-MISMATCH where `&p`, of type `got`, is passed to `inout`
    /// parameter `param` of `callee` and is not exactly its type: the
    /// callee writes through it, so a wider place would take a value its
    /// own type was not checked for, and a narrower one a value it cannot
    /// hold (review rv26 F12). No number widens here.
    fn inout_mismatch(&mut self, callee: &str, param: &FieldSig<'a>, p: Place<'a>, got: &Ty) {
        if self.annotation_pending(p) {
            return;
        }
        let want = &param.ty;
        let numeric = |t: &Ty| {
            matches!(
                t,
                Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Index(..) | Ty::Row(..)
            )
        };
        let differs =
            want.is_known() && got.is_known() && want != got && (numeric(want) || numeric(got));
        if !differs && self.mismatch(want, got).is_none() {
            return;
        }
        let (want_text, got_text) = (want.to_string(), got.to_string());
        let place = format!("argument {} of {callee}", param.name);
        let expr = format!("&{}", p.0.text().trim());
        let (start, end) = p.0.range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want_text),
                    ("place", &place),
                    ("got", &got_text),
                    ("expr", &expr),
                ],
            )
            .with_remedy(format!(
                "pass a place of type {want_text}: inout writes through it, so its type must be exactly the parameter's"
            ));
        self.out.diags.push(d);
    }
}
