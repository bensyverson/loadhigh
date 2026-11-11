//! Typed views of conditions: the clauses of an `if`, an `else if` and a
//! `guard` (rulings ▸ Forty-seventh round 8, 9 and 13; 02 ▸ Notes).
//!
//! A condition is clauses tried left to right, each seeing the bindings
//! before it. In the tree the clauses are direct children of their
//! statement: a test is its expression, `let PATTERN = e` a `LetClause`
//! and `let NAME` an `UnwrapClause`. The one-clause `if let PATTERN = e`
//! keeps its own node, `IfLet`, whose clause is a `LetClause` too.

use crate::syntax_kind::NodeKind;

use super::Name;
use super::expr::{Expr, Pattern, exprs_of};
use super::node::{Node, views};
use super::stmt::{Block, IfLetStmt, IfStmt};

views! {
    /// `guard CLAUSES else { … }`: the early exit.
    GuardStmt = GuardStmt;
    /// `let PATTERN = e`: binds the value of the optional `e`.
    LetClause = LetClause;
    /// `let NAME`: the optional `NAME` unwrapped under its own name.
    UnwrapClause = UnwrapClause;
}

/// One clause of a condition.
#[derive(Clone, Copy)]
pub enum Clause<'a> {
    /// `let b`.
    Unwrap(UnwrapClause<'a>),
    /// `let x = e`; `e` may be a spawn.
    Bind(LetClause<'a>),
    /// A `bool` expression.
    Test(Expr<'a>),
}

impl<'a> Clause<'a> {
    pub fn cast(n: Node<'a>) -> Option<Self> {
        if let Some(c) = UnwrapClause::cast(n) {
            return Some(Clause::Unwrap(c));
        }
        if let Some(c) = LetClause::cast(n) {
            return Some(Clause::Bind(c));
        }
        Expr::cast(n).map(Clause::Test)
    }

    pub fn syntax(&self) -> Node<'a> {
        match self {
            Clause::Unwrap(c) => c.0,
            Clause::Bind(c) => c.0,
            Clause::Test(e) => e.syntax(),
        }
    }
}

/// The clauses among a node's children, in order.
fn clauses_of<'a>(n: Node<'a>) -> Vec<Clause<'a>> {
    n.children().filter_map(Clause::cast).collect()
}

/// One branch of an `if`: its condition's clauses, empty for the final
/// `else` (and for a condition that did not parse), and its block.
#[derive(Clone)]
pub struct IfBranch<'a> {
    pub clauses: Vec<Clause<'a>>,
    pub block: Block<'a>,
}

impl<'a> IfStmt<'a> {
    /// Each branch, in order.
    pub fn if_branches(&self) -> Vec<IfBranch<'a>> {
        let mut out = Vec::new();
        let mut clauses = Vec::new();
        for n in self.0.children() {
            if let Some(block) = Block::cast(n) {
                out.push(IfBranch {
                    clauses: std::mem::take(&mut clauses),
                    block,
                });
            } else if let Some(c) = Clause::cast(n) {
                clauses.push(c);
            }
        }
        out
    }

    /// Every condition is one test: the `if` written as before conditions
    /// chained, whose condition is the branch's one expression.
    pub fn is_plain(&self) -> bool {
        self.if_branches()
            .iter()
            .all(|b| matches!(b.clauses.as_slice(), [] | [Clause::Test(_)]))
    }
}

impl<'a> IfLetStmt<'a> {
    fn clause(&self) -> Option<LetClause<'a>> {
        self.0.child(NodeKind::LetClause).map(LetClause)
    }

    /// The condition as clauses: its one `let PATTERN = e`.
    pub fn clauses(&self) -> Vec<Clause<'a>> {
        self.clause().map(Clause::Bind).into_iter().collect()
    }

    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.clause()?.pattern()
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        self.clause()?.value()
    }

    pub fn then_block(&self) -> Option<Block<'a>> {
        self.0.children().filter_map(Block::cast).next()
    }

    pub fn else_block(&self) -> Option<Block<'a>> {
        self.0.children().filter_map(Block::cast).nth(1)
    }
}

impl<'a> GuardStmt<'a> {
    pub fn clauses(&self) -> Vec<Clause<'a>> {
        clauses_of(self.0)
    }

    pub fn else_block(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> LetClause<'a> {
    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.0.child(NodeKind::Pattern).map(Pattern)
    }

    /// The value: an expression, which may be a spawn.
    pub fn value(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }
}

impl<'a> UnwrapClause<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }
}
