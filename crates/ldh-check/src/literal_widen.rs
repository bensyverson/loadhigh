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

use std::rc::Rc;

use ldh_diag::Code;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, BinOp, Expr, Name, Node};

use crate::binary::arith_of;
use crate::check::Checker;
use crate::symbols::FieldSig;
use crate::ty::{Ty, capped};

/// Where a literal-only local is declared, for D-ANNOTATION-NEEDED there.
#[derive(Debug)]
pub(crate) struct DeclSite {
    start: usize,
    end: usize,
    name: String,
    /// `var k`, the example's head.
    head: String,
    /// The initializer as written.
    value: String,
}

impl DeclSite {
    pub(crate) fn new(keyword: &str, name: Name<'_>, value: Expr<'_>) -> Rc<DeclSite> {
        Rc::new(DeclSite {
            start: name.token.start,
            end: name.token.end(),
            name: name.text.to_owned(),
            head: format!("{keyword} {}", name.text),
            value: value.syntax().text().trim().to_owned(),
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

/// `name = e` written as a compound assignment, `name op= rest`, where `e`
/// is `name op rest`, or `rest op name` for an operator whose sides may
/// swap; None where no compound assignment writes it.
fn compound(e: Expr<'_>, name: &str) -> Option<String> {
    let Expr::Binary(b) = e else { return None };
    let op = b.op()?;
    arith_of(op)?;
    let commutes = matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor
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
        let example = format!("{}: {ty} = {}", site.head, site.value);
        self.report(
            Code::AnnotationNeeded,
            site.start,
            site.end,
            &[("name", n), ("why", &why), ("example", &example)],
        );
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
