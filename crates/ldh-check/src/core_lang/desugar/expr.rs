//! Expressions. `expr` is on the recursion over nested expressions, so each
//! arm forwards to a helper and keeps no temporaries of its own (module
//! doc, project/gotchas.md).

use ldh_ir::ast::{Hidden, Sugar};
use ldh_syntax::ast::{
    ArrayRule, AwaitExpr, BinExpr, Expr as SExpr, IfExpr, IsExpr, LitKind, Literal, NameRef, Node,
    TemplatePart as STemplatePart, UnOp,
};

use super::{Constant, Desugarer};
use crate::core_lang::tree::{Expr, ExprKind, Ident, TemplatePart, Wait};
use crate::expr::MAX_EXPR_DEPTH;

impl<'a> Desugarer<'a, '_> {
    /// The Core of `e`.
    pub fn expr(&mut self, e: SExpr<'a>) -> Expr<'a> {
        if self.depth >= MAX_EXPR_DEPTH {
            return Expr::new(ExprKind::TooDeep, self.at(e.syntax()));
        }
        self.depth += 1;
        let out = match e {
            SExpr::Literal(l) => self.literal(l),
            SExpr::Name(n) => self.name_ref(n, false),
            SExpr::Binary(b) => self.binary(b),
            SExpr::Paren(p) => self.paren(p.0, p.inner()),
            SExpr::Call(c) => self.call_expr(c),
            SExpr::If(i) => self.if_expr(i),
            _ => self.other_expr(e),
        };
        self.depth -= 1;
        out
    }

    /// The Core of `e`, or a missing part of `parent`.
    pub fn opt_expr(&mut self, e: Option<SExpr<'a>>, parent: Node<'a>) -> Expr<'a> {
        match e {
            Some(e) => self.expr(e),
            None => self.missing(parent),
        }
    }

    /// The Core of `inner`, written in parentheses `paren`: the Core drops
    /// them, and [`Program::parens`](super::super::stmt::Program::parens)
    /// keeps their span for wording. It stands in `expr`'s place on the
    /// recursion, so it calls `expr` itself.
    #[inline(never)]
    fn paren(&mut self, paren: Node<'a>, inner: Option<SExpr<'a>>) -> Expr<'a> {
        let e = match inner {
            Some(i) => self.expr(i),
            None => return self.missing(paren),
        };
        // The innermost parentheses are recorded first; each enclosing
        // pair replaces them, so the outermost stands.
        let o = e.origin;
        self.parens.insert((o.file, o.span), super::span_of(paren));
        e
    }

    pub fn missing(&self, parent: Node<'a>) -> Expr<'a> {
        Expr::new(ExprKind::Missing, self.hidden(parent, Hidden::Implied))
    }

    fn boxed(&mut self, e: Option<SExpr<'a>>, parent: Node<'a>) -> Box<Expr<'a>> {
        Box::new(self.opt_expr(e, parent))
    }

    #[inline(never)]
    fn literal(&mut self, l: Literal<'a>) -> Expr<'a> {
        let origin = self.at(l.0);
        if l.kind() == LitKind::String && l.holes().next().is_some() {
            let parts = l
                .parts()
                .map(|p| match p {
                    STemplatePart::Text(t) => TemplatePart::Text(t.text),
                    STemplatePart::Hole(h) => TemplatePart::Hole {
                        expr: h.expr().map(|e| self.expr(e)),
                        format: h.format().map(|f| f.text),
                    },
                })
                .collect();
            return Expr::new(ExprKind::Template(parts), origin);
        }
        Expr::new(ExprKind::Lit(l.kind(), l.text()), origin)
    }

    /// A name; an untyped top-level `let`'s value at its use, unless a
    /// local, an owner's field or (read as a value in an actor) a root
    /// `Actor` field of that name hides it (part 12 ▸ The sugar table: the
    /// use keeps its own origin, so messages name it). `field_base`: it is
    /// the base of a field read, which an actor's root field does not hide.
    #[inline(never)]
    fn name_ref(&mut self, n: NameRef<'a>, field_base: bool) -> Expr<'a> {
        let origin = self.at(n.0);
        let Some(name) = n.name() else {
            return Expr::new(ExprKind::Missing, origin);
        };
        let constant = self.constants.get(name.text).copied();
        let origin = origin.with_sugar(Sugar::Constant);
        match constant {
            _ if self.hides_constant(name.text, field_base) => {
                Expr::new(ExprKind::Name(name.text), self.at(n.0))
            }
            Some(Constant::Folded(v)) => Expr::new(ExprKind::Folded(v), origin),
            Some(Constant::Literal { value, negated }) => {
                let kind = ExprKind::Lit(value.kind(), value.text());
                if negated {
                    // The use's CST link is the negation's: the literal
                    // inside is a hidden copy, so no two nodes write one
                    // side-table entry (review rv42 m4).
                    let inner = self.hidden(n.0, Hidden::Copy).with_sugar(Sugar::Constant);
                    let lit = Box::new(Expr::new(kind, inner));
                    Expr::new(ExprKind::Unary(UnOp::Neg, lit), origin)
                } else {
                    Expr::new(kind, origin)
                }
            }
            None => Expr::new(ExprKind::Name(name.text), self.at(n.0)),
        }
    }

    /// A binary operator. Its left spine (`a + b + c` is `(a + b) + c`) is
    /// walked by a loop, not recursion, as today's checker walks it, so a
    /// long chain is no deeper than its deepest operand.
    #[inline(never)]
    fn binary(&mut self, b: BinExpr<'a>) -> Expr<'a> {
        let mut spine = vec![b];
        while let Some(SExpr::Binary(l)) = spine.last().and_then(|s| s.lhs()) {
            spine.push(l);
        }
        let bottom = spine.last().copied().unwrap_or(b);
        let mut acc = self.opt_expr(bottom.lhs(), bottom.0);
        for node in spine.into_iter().rev() {
            let origin = self.at(node.0);
            let r = self.boxed(node.rhs(), node.0);
            acc = match node.op() {
                Some(op) => Expr::new(ExprKind::Binary(op, Box::new(acc), r), origin),
                None => Expr::new(ExprKind::Missing, origin),
            };
        }
        acc
    }

    #[inline(never)]
    fn if_expr(&mut self, i: IfExpr<'a>) -> Expr<'a> {
        let c = self.boxed(i.cond(), i.0);
        let a = self.boxed(i.then_value(), i.0);
        let b = self.boxed(i.else_value(), i.0);
        Expr::new(ExprKind::If(c, a, b), self.at(i.0))
    }

    /// The forms no row rewrites, each its own core form.
    #[inline(never)]
    fn other_expr(&mut self, e: SExpr<'a>) -> Expr<'a> {
        let n = e.syntax();
        let kind = match e {
            SExpr::Unary(u) => match u.op() {
                Some(op) => ExprKind::Unary(op, self.boxed(u.operand(), n)),
                None => ExprKind::Missing,
            },
            SExpr::Cast(c) => ExprKind::Cast(c.kind(), self.boxed(c.operand(), n), c.ty()),
            SExpr::Is(i) => self.is_expr(i),
            SExpr::Field(f) => match (f.name(), f.base()) {
                // Bare, as members.rs ▸ field reads it; a parenthesized
                // name is a value.
                (Some(m), Some(SExpr::Name(b))) => {
                    ExprKind::Field(Box::new(self.name_ref(b, true)), Ident::of(m))
                }
                (Some(m), base) => ExprKind::Field(self.boxed(base, n), Ident::of(m)),
                (None, _) => ExprKind::Missing,
            },
            SExpr::OptField(f) => match f.name() {
                Some(m) => ExprKind::OptField(self.boxed(f.base(), n), Ident::of(m)),
                None => ExprKind::Missing,
            },
            SExpr::Coalesce(c) => {
                ExprKind::Coalesce(self.boxed(c.lhs(), n), self.boxed(c.rhs(), n))
            }
            SExpr::MapOf(m) => ExprKind::MapOf(self.boxed(m.base(), n)),
            SExpr::SceneMap(_) => ExprKind::SceneMap,
            SExpr::Index(i) => ExprKind::Index(self.boxed(i.base(), n), self.boxed(i.index(), n)),
            SExpr::Tuple(t) => ExprKind::Tuple(t.items().map(|x| self.expr(x)).collect()),
            SExpr::List(l) => ExprKind::List(l.items().map(|x| self.expr(x)).collect()),
            SExpr::Rule(r) => self.rule(r),
            SExpr::Member(m) => ExprKind::Member(m.name().map(Ident::of)),
            SExpr::Spawn(s) => ExprKind::Spawn(Box::new(self.spawn(
                s.0,
                s.kind_name(),
                &s.args().collect::<Vec<_>>(),
                s.pool(),
            ))),
            SExpr::Await(a) => self.await_expr(a),
            // `expr` handles the rest itself.
            SExpr::Literal(_)
            | SExpr::Name(_)
            | SExpr::Binary(_)
            | SExpr::Paren(_)
            | SExpr::Call(_)
            | SExpr::If(_) => ExprKind::Missing,
        };
        Expr::new(kind, self.at(n))
    }

    fn is_expr(&mut self, i: IsExpr<'a>) -> ExprKind<'a> {
        ExprKind::Is {
            subject: self.boxed(i.operand(), i.0),
            union: i.qualifier().map(Ident::of),
            variant: i.variant().map(Ident::of),
        }
    }

    /// `[for i in lo..hi: e]`; its binder is a local of the body alone.
    fn rule(&mut self, r: ArrayRule<'a>) -> ExprKind<'a> {
        let lo = self.boxed(r.from(), r.0);
        let hi = self.boxed(r.to(), r.0);
        self.scopes.push();
        if let Some(b) = r.name() {
            self.scopes.bind(b.text, ());
        }
        let body = self.boxed(r.body(), r.0);
        self.scopes.pop();
        ExprKind::Rule {
            binder: r.name().map(Ident::of),
            lo,
            hi,
            body,
        }
    }

    fn await_expr(&mut self, a: AwaitExpr<'a>) -> ExprKind<'a> {
        match a.0.child(ldh_syntax::NodeKind::WaitExpr) {
            Some(w) => ExprKind::Await(Box::new(self.wait(w))),
            None => ExprKind::Missing,
        }
    }

    /// What an `await` waits on: a task call, whose arguments go in
    /// parameter order, or a presentation wait with its operands.
    pub fn wait(&mut self, w: Node<'a>) -> Wait<'a> {
        match w.child(ldh_syntax::NodeKind::Place) {
            Some(p) => {
                let args: Vec<_> = super::args_of(w);
                Wait::Call(self.place_call(w, ldh_syntax::ast::Place(p), &args))
            }
            None => Wait::Form {
                node: w,
                operands: self.operands(w),
            },
        }
    }

    /// Every expression under `n`, outside its blocks, in source order,
    /// desugared: the operands of a form no row rewrites.
    pub fn operands(&mut self, n: Node<'a>) -> Vec<Expr<'a>> {
        let mut out = Vec::new();
        for c in n.children() {
            if let Some(e) = SExpr::cast(c) {
                out.push(self.expr(e));
            } else if c.kind() != ldh_syntax::NodeKind::Block {
                out.extend(self.operands(c));
            }
        }
        out
    }
}
