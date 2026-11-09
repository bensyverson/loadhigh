//! Typed views of blocks and statements.

use crate::syntax_kind::NodeKind;
use crate::token::TokenKind;

use super::Name;
use super::expr::{Arg, BinOp, Expr, Pattern, Place, TypeRef, args_of, exprs_of};
use super::node::{Node, views};

views! {
    Block = Block;
    LetStmt = LetStmt;
    VarStmt = VarStmt;
    AssignStmt = Assign;
    CallStmt = CallStmt;
    IfStmt = IfStmt;
    IfLetStmt = IfLet;
    MatchStmt = MatchStmt;
    Arm = Arm;
    ForStmt = ForStmt;
    SpawnStmt = SpawnStmt;
}

/// What a statement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StmtKind {
    Let,
    Var,
    Assign,
    Call,
    If,
    IfLet,
    Match,
    While,
    Loop,
    Repeat,
    For,
    Break,
    Continue,
    Return,
    Spawn,
    Kill,
    Goto,
    Emit,
    Play,
    Music,
    Anim,
    Text,
    Await,
    Wait,
    Yield,
    Race,
    Par,
    Suspend,
    Cut,
    Allow,
    /// A test block's own statement (`press`, `expect`, …).
    Test,
}

impl StmtKind {
    pub fn of(kind: NodeKind) -> Option<StmtKind> {
        use NodeKind as N;
        Some(match kind {
            N::LetStmt => StmtKind::Let,
            N::VarStmt => StmtKind::Var,
            N::Assign => StmtKind::Assign,
            N::CallStmt => StmtKind::Call,
            N::IfStmt => StmtKind::If,
            N::IfLet => StmtKind::IfLet,
            N::MatchStmt => StmtKind::Match,
            N::WhileStmt => StmtKind::While,
            N::LoopStmt => StmtKind::Loop,
            N::RepeatStmt => StmtKind::Repeat,
            N::ForStmt => StmtKind::For,
            N::BreakStmt => StmtKind::Break,
            N::ContinueStmt => StmtKind::Continue,
            N::ReturnStmt => StmtKind::Return,
            N::SpawnStmt => StmtKind::Spawn,
            N::KillStmt => StmtKind::Kill,
            N::GotoStmt => StmtKind::Goto,
            N::EmitStmt => StmtKind::Emit,
            N::PlayStmt => StmtKind::Play,
            N::MusicStmt => StmtKind::Music,
            N::AnimStmt => StmtKind::Anim,
            N::TextStmt => StmtKind::Text,
            N::AwaitStmt => StmtKind::Await,
            N::WaitStmt => StmtKind::Wait,
            N::YieldStmt => StmtKind::Yield,
            N::RaceStmt => StmtKind::Race,
            N::ParStmt => StmtKind::Par,
            N::SuspendStmt => StmtKind::Suspend,
            N::CutStmt => StmtKind::Cut,
            N::AllowStmt => StmtKind::Allow,
            N::TestStmt => StmtKind::Test,
            _ => return None,
        })
    }
}

/// A statement: the kinds a checker reads closely have their own view; the
/// rest are [`Stmt::Other`], read through their child expressions and
/// blocks.
#[derive(Clone, Copy)]
pub enum Stmt<'a> {
    Let(LetStmt<'a>),
    Var(VarStmt<'a>),
    Assign(AssignStmt<'a>),
    Call(CallStmt<'a>),
    If(IfStmt<'a>),
    IfLet(IfLetStmt<'a>),
    Match(MatchStmt<'a>),
    For(ForStmt<'a>),
    Spawn(SpawnStmt<'a>),
    Other(StmtKind, Node<'a>),
}

impl<'a> Stmt<'a> {
    pub fn cast(n: Node<'a>) -> Option<Self> {
        let kind = StmtKind::of(n.kind())?;
        Some(match kind {
            StmtKind::Let => Stmt::Let(LetStmt(n)),
            StmtKind::Var => Stmt::Var(VarStmt(n)),
            StmtKind::Assign => Stmt::Assign(AssignStmt(n)),
            StmtKind::Call => Stmt::Call(CallStmt(n)),
            StmtKind::If => Stmt::If(IfStmt(n)),
            StmtKind::IfLet => Stmt::IfLet(IfLetStmt(n)),
            StmtKind::Match => Stmt::Match(MatchStmt(n)),
            StmtKind::For => Stmt::For(ForStmt(n)),
            StmtKind::Spawn => Stmt::Spawn(SpawnStmt(n)),
            k => Stmt::Other(k, n),
        })
    }

    pub fn kind(&self) -> StmtKind {
        StmtKind::of(self.syntax().kind()).expect("a statement node")
    }

    pub fn syntax(&self) -> Node<'a> {
        match self {
            Stmt::Let(s) => s.0,
            Stmt::Var(s) => s.0,
            Stmt::Assign(s) => s.0,
            Stmt::Call(s) => s.0,
            Stmt::If(s) => s.0,
            Stmt::IfLet(s) => s.0,
            Stmt::Match(s) => s.0,
            Stmt::For(s) => s.0,
            Stmt::Spawn(s) => s.0,
            Stmt::Other(_, n) => *n,
        }
    }

    /// The statement's direct child expressions, in order.
    pub fn exprs(&self) -> impl Iterator<Item = Expr<'a>> + 'a {
        exprs_of(self.syntax())
    }

    /// The statement's direct child blocks, in order.
    pub fn blocks(&self) -> impl Iterator<Item = Block<'a>> + 'a {
        self.syntax().children().filter_map(Block::cast)
    }
}

/// The statements among a node's children (a block, an owner body, a test
/// block).
pub fn stmts_of<'a>(n: Node<'a>) -> impl Iterator<Item = Stmt<'a>> + 'a {
    n.children().filter_map(Stmt::cast)
}

impl<'a> Block<'a> {
    pub fn stmts(&self) -> impl Iterator<Item = Stmt<'a>> + 'a {
        stmts_of(self.0)
    }
}

/// The value of a `let`, `var` or assignment: an expression, which may be a
/// spawn or an await.
fn value_of(n: Node<'_>) -> Option<Expr<'_>> {
    exprs_of(n).next()
}

impl<'a> LetStmt<'a> {
    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.0.child(NodeKind::Pattern).map(Pattern)
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }

    pub fn else_block(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> VarStmt<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }
}

impl<'a> AssignStmt<'a> {
    pub fn place(&self) -> Option<Place<'a>> {
        self.0.child(NodeKind::Place).map(Place)
    }

    /// The operator of a compound assignment (`Add` for `+=`); None for `=`.
    pub fn op(&self) -> Option<BinOp> {
        self.0
            .tokens()
            .find(|t| t.kind != TokenKind::Eq)
            .and_then(|t| BinOp::of(t.kind))
    }

    pub fn is_compound(&self) -> bool {
        self.op().is_some()
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }
}

impl<'a> CallStmt<'a> {
    pub fn callee(&self) -> Option<Place<'a>> {
        self.0.child(NodeKind::Place).map(Place)
    }

    pub fn args(&self) -> impl Iterator<Item = Arg<'a>> + 'a {
        args_of(self.0)
    }
}

impl<'a> IfStmt<'a> {
    /// Each branch: its condition (None for the final `else`) and block.
    pub fn branches(&self) -> Vec<(Option<Expr<'a>>, Block<'a>)> {
        let mut out = Vec::new();
        let mut cond = None;
        for n in self.0.children() {
            if let Some(b) = Block::cast(n) {
                out.push((cond.take(), b));
            } else if let Some(e) = Expr::cast(n) {
                cond = Some(e);
            }
        }
        out
    }
}

impl<'a> IfLetStmt<'a> {
    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.0.child(NodeKind::Pattern).map(Pattern)
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }

    pub fn then_block(&self) -> Option<Block<'a>> {
        self.0.children().filter_map(Block::cast).next()
    }

    pub fn else_block(&self) -> Option<Block<'a>> {
        self.0.children().filter_map(Block::cast).nth(1)
    }
}

impl<'a> MatchStmt<'a> {
    pub fn scrutinee(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }

    pub fn arms(&self) -> impl Iterator<Item = Arm<'a>> + 'a {
        self.0.children().filter_map(Arm::cast)
    }
}

impl<'a> Arm<'a> {
    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.0.child(NodeKind::Pattern).map(Pattern)
    }

    /// The `if` guard and, for an arm without a block, its value.
    pub fn exprs(&self) -> impl Iterator<Item = Expr<'a>> + 'a {
        exprs_of(self.0)
    }

    pub fn block(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> ForStmt<'a> {
    pub fn pattern(&self) -> Option<Pattern<'a>> {
        self.0.child(NodeKind::Pattern).map(Pattern)
    }

    pub fn iterable(&self) -> Option<Expr<'a>> {
        value_of(self.0)
    }

    pub fn body(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> SpawnStmt<'a> {
    pub fn kind_name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn args(&self) -> impl Iterator<Item = Arg<'a>> + 'a {
        args_of(self.0)
    }

    pub fn else_block(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}
