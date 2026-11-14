//! `let` and patterns: the rows `let P = e else { … }`, `let (a, b) = (x,
//! y)` and `let (a, b): v2 = e` (part 12 ▸ The sugar table), and a
//! destructuring's component count, worded as tuples.rs words it.

use ldh_diag::Code;
use ldh_ir::ast::{Hidden, Sugar};
use ldh_syntax::ast::{
    Expr as SExpr, LetStmt, Node, Pattern as SPattern, PatternShape, TupleExpr, TypeShape,
};

use super::Desugarer;
use crate::core_lang::stmt::{Clause, Pattern, PatternKind, Stmt, StmtKind};
use crate::core_lang::tree::{Expr, ExprKind, Ident};

/// The tuple `e` is, inside any parentheses.
fn whole_tuple(e: SExpr<'_>) -> Option<TupleExpr<'_>> {
    match e {
        SExpr::Paren(p) => p.inner().and_then(whole_tuple),
        SExpr::Tuple(t) => Some(t),
        _ => None,
    }
}

/// The axes of a written `v2` or `vel2`, the types a two-name pattern
/// destructures by its fields.
fn vector_axes(ty: Option<ldh_syntax::ast::TypeRef<'_>>) -> Option<[&'static str; 2]> {
    match ty?.shape() {
        TypeShape::Named {
            path,
            optional: false,
        } if matches!(path.as_slice(), [one] if one.text == "v2" || one.text == "vel2") => {
            Some(["x", "y"])
        }
        _ => None,
    }
}

impl<'a> Desugarer<'a, '_> {
    pub(super) fn let_stmt(&mut self, l: LetStmt<'a>, out: &mut Vec<Stmt<'a>>) {
        let origin = self.at(l.0);
        if l.else_block().is_some() {
            return self.let_else(l, out);
        }
        let shape = l.pattern().map(|p| (p, p.shape()));
        if let Some((p, PatternShape::Tuple(subs))) = shape {
            if l.ty().is_none()
                && let Some(t) = l.value().and_then(whole_tuple)
            {
                let items: Vec<SExpr<'a>> = t.items().collect();
                if items.len() == subs.len() {
                    // Every value first, in the scope before the statement.
                    let values = items.into_iter().map(|e| self.expr(e)).collect();
                    let binders: Vec<Pattern<'a>> =
                        subs.into_iter().map(|s| self.pattern(s)).collect();
                    for b in &binders {
                        self.bind_pattern(b);
                    }
                    out.push(Stmt {
                        kind: StmtKind::Destructure { binders, values },
                        origin: origin.with_sugar(Sugar::Destructure),
                    });
                    return;
                }
                self.destructuring_count(p, t.0, subs.len(), items.len());
            }
            if let (Some(axes), 2) = (vector_axes(l.ty()), subs.len()) {
                return self.vector_destructure(l, p, &subs, axes, out);
            }
            // `let (a, b) = v` with no written type and a value that is no
            // tuple literal: destructured as a vector, which the elaborator
            // holds the value to (elab/stmts.rs ▸ let_stmt; question 432).
            if l.ty().is_none()
                && subs.len() == 2
                && l.value().is_some_and(|v| whole_tuple(v).is_none())
            {
                return self.vector_destructure(l, p, &subs, ["x", "y"], out);
            }
        }
        let value = l.value().map(|e| self.expr(e));
        let pattern = match l.pattern() {
            Some(p) => self.pattern(p),
            None => self.wildcard(l.0),
        };
        self.bind_pattern(&pattern);
        out.push(Stmt {
            kind: StmtKind::Let {
                mutable: false,
                pattern,
                ty: l.ty(),
                value,
            },
            origin,
        });
    }

    /// `let P = e else { … }`: the guard's one-clause form (02:33).
    fn let_else(&mut self, l: LetStmt<'a>, out: &mut Vec<Stmt<'a>>) {
        let origin = self.at(l.0).with_sugar(Sugar::LetElse);
        // A component count is the pattern's, else or not (review rv42 m1).
        if let (Some(p), None, Some(t)) = (l.pattern(), l.ty(), l.value().and_then(whole_tuple))
            && let PatternShape::Tuple(subs) = p.shape()
            && t.items().count() != subs.len()
        {
            self.destructuring_count(p, t.0, subs.len(), t.items().count());
        }
        let value = l.value().map(|e| self.expr(e));
        let pattern = match l.pattern() {
            Some(p) => self.pattern(p),
            None => self.wildcard(l.0),
        };
        let else_block = Some(self.block(l.else_block(), l.0));
        // As a guard's, the binder escapes into the rest of the block.
        self.bind_pattern(&pattern);
        // The guard carries the statement's CST link; its one clause is a
        // hidden copy, so no two Core nodes write one side-table entry.
        let clause = self.hidden(l.0, Hidden::Copy).with_sugar(Sugar::LetElse);
        out.push(Stmt {
            kind: StmtKind::Guard {
                clauses: vec![Clause::Let {
                    pattern,
                    value,
                    unwrap_in_place: false,
                    origin: clause,
                }],
                else_block,
            },
            origin,
        });
    }

    /// `let (a, b): v2 = e`: `let %t: v2 = e; let a = %t.x; let b = %t.y`.
    fn vector_destructure(
        &mut self,
        l: LetStmt<'a>,
        p: SPattern<'a>,
        subs: &[SPattern<'a>],
        axes: [&'static str; 2],
        out: &mut Vec<Stmt<'a>>,
    ) {
        let whole = self
            .hidden(p.0, Hidden::Temporary)
            .with_sugar(Sugar::VectorDestructure);
        let value = l.value().map(|e| self.expr(e));
        let t = self.temp();
        out.push(Stmt {
            kind: StmtKind::Let {
                mutable: false,
                pattern: Pattern {
                    kind: PatternKind::Temp(t),
                    origin: whole,
                },
                ty: l.ty(),
                value,
            },
            origin: self.at(l.0).with_sugar(Sugar::VectorDestructure),
        });
        for (sub, axis) in subs.iter().zip(axes) {
            let made = self
                .hidden(sub.0, Hidden::Copy)
                .with_sugar(Sugar::VectorDestructure);
            let read = Expr::new(ExprKind::Temp(t), whole);
            let axis = Ident {
                text: axis,
                span: made.span,
            };
            let value = Expr::new(ExprKind::Field(Box::new(read), axis), made);
            let pattern = self.pattern(*sub);
            self.bind_pattern(&pattern);
            out.push(Stmt {
                kind: StmtKind::Let {
                    mutable: false,
                    pattern,
                    ty: None,
                    value: Some(value),
                },
                origin: made,
            });
        }
    }

    /// D-TYPE-MISMATCH for `let (a, b) = (1, 2, 3)`, as tuples.rs ▸
    /// destructuring_count words it.
    fn destructuring_count(
        &mut self,
        p: SPattern<'a>,
        value: Node<'a>,
        names: usize,
        items: usize,
    ) {
        let want = format!("{names} components");
        let got = format!("{items} components");
        let place = format!("let {}", p.0.text().trim());
        let (start, end) = value.range();
        let d = ldh_diag::Diagnostic::from_catalog(
            Code::TypeMismatch,
            self.parse.span(start, end),
            &[
                ("want", &want),
                ("place", &place),
                ("got", &got),
                ("expr", value.text().trim()),
            ],
        )
        .expect("08's template, filled with its holes")
        .with_remedy("give the pattern one name for each component");
        self.push(d);
    }

    pub(super) fn wildcard(&self, n: Node<'a>) -> Pattern<'a> {
        Pattern {
            kind: PatternKind::Wildcard,
            origin: self.hidden(n, Hidden::Implied),
        }
    }

    pub(super) fn pattern(&mut self, p: SPattern<'a>) -> Pattern<'a> {
        let kind = match p.shape() {
            PatternShape::Wildcard => PatternKind::Wildcard,
            PatternShape::Keyword(k) => PatternKind::Keyword(k.text),
            PatternShape::Literal(t) => PatternKind::Literal(t.text(p.0.source)),
            PatternShape::Path { path, subs: None } if path.len() == 1 => {
                PatternKind::Name(Ident::of(path[0]))
            }
            PatternShape::Path { path, subs } => PatternKind::Path {
                path: path.into_iter().map(Ident::of).collect(),
                subs: subs.map(|ss| ss.into_iter().map(|s| self.pattern(s)).collect()),
            },
            PatternShape::Member { name, subs } => PatternKind::Member {
                name: Ident::of(name),
                subs: subs.map(|ss| ss.into_iter().map(|s| self.pattern(s)).collect()),
            },
            PatternShape::Tuple(ss) => {
                PatternKind::Tuple(ss.into_iter().map(|s| self.pattern(s)).collect())
            }
        };
        Pattern {
            kind,
            origin: self.at(p.0),
        }
    }

    /// Binds a pattern's names in the current scope. A lone name in a
    /// `match` arm is a binder whatever is declared (patterns.rs ▸
    /// bind_pattern; 03 Revision 17).
    pub(super) fn bind_pattern(&mut self, p: &Pattern<'a>) {
        match &p.kind {
            PatternKind::Name(n) => {
                self.scopes.bind(n.text, ());
            }
            PatternKind::Path {
                subs: Some(subs), ..
            }
            | PatternKind::Member {
                subs: Some(subs), ..
            }
            | PatternKind::Tuple(subs) => {
                for s in subs {
                    self.bind_pattern(s);
                }
            }
            _ => {}
        }
    }
}
