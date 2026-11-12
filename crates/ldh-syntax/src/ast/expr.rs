//! Typed views of expressions, arguments, places, patterns and types.

use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

use super::Name;
use super::node::{Element, Node, views};

views! {
    Literal = Literal;
    NameRef = NameRef;
    BinExpr = BinExpr;
    UnaryExpr = UnaryExpr;
    CastExpr = CastExpr;
    IsExpr = IsExpr;
    FieldExpr = FieldExpr;
    /// `b?.vx`: a field reached through an optional, skipped when it is
    /// none (rulings ▸ Fifty-first round 12).
    OptFieldExpr = OptFieldExpr;
    /// `a ?? d`: `a`'s value, or `d` when `a` is none.
    CoalesceExpr = CoalesceExpr;
    MapOf = MapOf;
    IndexExpr = IndexExpr;
    CallExpr = CallExpr;
    ParenExpr = ParenExpr;
    TupleExpr = TupleExpr;
    ListExpr = ListExpr;
    /// `[for i in 0..N: e]`: an array written as a rule.
    ArrayRule = ArrayRule;
    IfExpr = IfExpr;
    SpawnExpr = SpawnExpr;
    AwaitExpr = AwaitExpr;
    SceneMap = SceneMap;
    /// `.down`: an enum member or union variant named by the expected type.
    ImplicitMember = ImplicitMember;
    /// One argument of a call: `x`, `label: x` or `&place`.
    Arg = Arg;
    /// An assignable path: `a`, `a.b`, `a[i].b`.
    Place = Place;
    Pattern = Pattern;
    TypeRef = Type;
}

/// An expression.
#[derive(Clone, Copy)]
pub enum Expr<'a> {
    Literal(Literal<'a>),
    Name(NameRef<'a>),
    Binary(BinExpr<'a>),
    Unary(UnaryExpr<'a>),
    Cast(CastExpr<'a>),
    Is(IsExpr<'a>),
    Field(FieldExpr<'a>),
    OptField(OptFieldExpr<'a>),
    Coalesce(CoalesceExpr<'a>),
    MapOf(MapOf<'a>),
    Index(IndexExpr<'a>),
    Call(CallExpr<'a>),
    Paren(ParenExpr<'a>),
    Tuple(TupleExpr<'a>),
    List(ListExpr<'a>),
    Rule(ArrayRule<'a>),
    If(IfExpr<'a>),
    Spawn(SpawnExpr<'a>),
    Await(AwaitExpr<'a>),
    SceneMap(SceneMap<'a>),
    Member(ImplicitMember<'a>),
}

impl<'a> Expr<'a> {
    pub fn cast(n: Node<'a>) -> Option<Self> {
        use NodeKind as N;
        Some(match n.kind() {
            N::Literal => Expr::Literal(Literal(n)),
            N::NameRef => Expr::Name(NameRef(n)),
            N::BinExpr => Expr::Binary(BinExpr(n)),
            N::UnaryExpr => Expr::Unary(UnaryExpr(n)),
            N::CastExpr => Expr::Cast(CastExpr(n)),
            N::IsExpr => Expr::Is(IsExpr(n)),
            N::FieldExpr => Expr::Field(FieldExpr(n)),
            N::OptFieldExpr => Expr::OptField(OptFieldExpr(n)),
            N::CoalesceExpr => Expr::Coalesce(CoalesceExpr(n)),
            N::MapOf => Expr::MapOf(MapOf(n)),
            N::IndexExpr => Expr::Index(IndexExpr(n)),
            N::CallExpr => Expr::Call(CallExpr(n)),
            N::ParenExpr => Expr::Paren(ParenExpr(n)),
            N::TupleExpr => Expr::Tuple(TupleExpr(n)),
            N::ListExpr => Expr::List(ListExpr(n)),
            N::ArrayRule => Expr::Rule(ArrayRule(n)),
            N::IfExpr => Expr::If(IfExpr(n)),
            N::SpawnExpr => Expr::Spawn(SpawnExpr(n)),
            N::AwaitExpr => Expr::Await(AwaitExpr(n)),
            N::SceneMap => Expr::SceneMap(SceneMap(n)),
            N::ImplicitMember => Expr::Member(ImplicitMember(n)),
            _ => return None,
        })
    }

    pub fn syntax(&self) -> Node<'a> {
        match self {
            Expr::Literal(e) => e.0,
            Expr::Name(e) => e.0,
            Expr::Binary(e) => e.0,
            Expr::Unary(e) => e.0,
            Expr::Cast(e) => e.0,
            Expr::Is(e) => e.0,
            Expr::Field(e) => e.0,
            Expr::OptField(e) => e.0,
            Expr::Coalesce(e) => e.0,
            Expr::MapOf(e) => e.0,
            Expr::Index(e) => e.0,
            Expr::Call(e) => e.0,
            Expr::Paren(e) => e.0,
            Expr::Tuple(e) => e.0,
            Expr::List(e) => e.0,
            Expr::Rule(e) => e.0,
            Expr::If(e) => e.0,
            Expr::Spawn(e) => e.0,
            Expr::Await(e) => e.0,
            Expr::SceneMap(e) => e.0,
            Expr::Member(e) => e.0,
        }
    }
}

/// The expressions among a node's children, in order.
pub fn exprs_of<'a>(n: Node<'a>) -> impl Iterator<Item = Expr<'a>> + 'a {
    n.children().filter_map(Expr::cast)
}

pub(super) fn nth_expr(n: Node<'_>, i: usize) -> Option<Expr<'_>> {
    exprs_of(n).nth(i)
}

pub(super) fn last_word(n: Node<'_>) -> Option<Name<'_>> {
    n.words().last()
}

/// What a literal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LitKind {
    Int,
    Fixed,
    String,
    Char,
    True,
    False,
    None,
    Back,
}

impl<'a> Literal<'a> {
    pub fn token(&self) -> Option<Token> {
        self.0.tokens().next()
    }

    pub fn kind(&self) -> LitKind {
        let Some(t) = self.token() else {
            return LitKind::None;
        };
        match t.kind {
            TokenKind::Int | TokenKind::Hex | TokenKind::Bin => LitKind::Int,
            TokenKind::Fixed => LitKind::Fixed,
            TokenKind::String | TokenKind::Quote | TokenKind::RawString => LitKind::String,
            TokenKind::Char => LitKind::Char,
            _ => match t.text(self.0.source) {
                "true" => LitKind::True,
                "false" => LitKind::False,
                "back" => LitKind::Back,
                _ => LitKind::None,
            },
        }
    }

    pub fn text(&self) -> &'a str {
        self.0.text()
    }
}

impl<'a> NameRef<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().next()
    }
}

/// A binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Range,
    RangeIncl,
    BitAnd,
    BitXor,
    BitOr,
    Shl,
    Shr,
    Add,
    Sub,
    SatAdd,
    SatSub,
    /// `+%`: a wrap meant on purpose (rulings ▸ Fifty-second round 1).
    WrapAdd,
    WrapSub,
    Mul,
    WrapMul,
    Div,
    Rem,
}

impl BinOp {
    /// The operator a token spells, as a binary or a compound-assignment
    /// operator (`+=` is `Add`).
    pub fn of(kind: TokenKind) -> Option<BinOp> {
        use TokenKind as T;
        Some(match kind {
            T::PipePipe => BinOp::Or,
            T::AmpAmp => BinOp::And,
            T::EqEq => BinOp::Eq,
            T::Neq => BinOp::Ne,
            T::Lt => BinOp::Lt,
            T::Le => BinOp::Le,
            T::Gt => BinOp::Gt,
            T::Ge => BinOp::Ge,
            T::DotDot => BinOp::Range,
            T::DotDotEq | T::DotDotDot => BinOp::RangeIncl,
            T::Amp | T::AmpEq => BinOp::BitAnd,
            T::Caret | T::CaretEq => BinOp::BitXor,
            T::Pipe | T::PipeEq => BinOp::BitOr,
            T::Shl | T::ShlEq => BinOp::Shl,
            T::Shr | T::ShrEq => BinOp::Shr,
            T::Plus | T::PlusEq => BinOp::Add,
            T::Minus | T::MinusEq => BinOp::Sub,
            T::SatAdd | T::SatAddEq => BinOp::SatAdd,
            T::SatSub | T::SatSubEq => BinOp::SatSub,
            T::WrapAdd | T::WrapAddEq => BinOp::WrapAdd,
            T::WrapSub | T::WrapSubEq => BinOp::WrapSub,
            T::WrapMul | T::WrapMulEq => BinOp::WrapMul,
            T::Star | T::StarEq => BinOp::Mul,
            T::Slash | T::SlashEq => BinOp::Div,
            T::Percent | T::PercentEq => BinOp::Rem,
            _ => return None,
        })
    }

    pub const fn is_comparison(self) -> bool {
        matches!(
            self,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        )
    }

    pub const fn is_logic(self) -> bool {
        matches!(self, BinOp::And | BinOp::Or)
    }
}

impl<'a> BinExpr<'a> {
    /// The operator; `and`/`or` spelled as words read as `&&`/`||`.
    pub fn op(&self) -> Option<BinOp> {
        self.0.tokens().find_map(|t| match t.kind {
            TokenKind::Ident => match t.text(self.0.source) {
                "and" => Some(BinOp::And),
                "or" => Some(BinOp::Or),
                _ => None,
            },
            k => BinOp::of(k),
        })
    }

    pub fn op_token(&self) -> Option<Token> {
        self.0.tokens().next()
    }

    pub fn lhs(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn rhs(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 1)
    }
}

/// A unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

impl<'a> UnaryExpr<'a> {
    pub fn op(&self) -> Option<UnOp> {
        self.0.tokens().next().map(|t| match t.kind {
            TokenKind::Minus => UnOp::Neg,
            TokenKind::Tilde => UnOp::BitNot,
            _ => UnOp::Not,
        })
    }

    pub fn operand(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }
}

/// `as` (checked in the interpreter) or `as!` (wraps, never checked).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastKind {
    Checked,
    Wrapping,
}

impl<'a> CastExpr<'a> {
    pub fn kind(&self) -> CastKind {
        if self.0.has_token(TokenKind::AsBang) {
            CastKind::Wrapping
        } else {
            CastKind::Checked
        }
    }

    pub fn operand(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }
}

impl<'a> IsExpr<'a> {
    pub fn operand(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    /// The variant tested: `Fire` in `x is .Fire` and in `x is Action.Fire`.
    pub fn variant(&self) -> Option<Name<'a>> {
        last_word(self.0).filter(|w| w.text != "is")
    }

    /// The union named before the variant, in `x is Action.Fire`.
    pub fn qualifier(&self) -> Option<Name<'a>> {
        let words: Vec<Name<'a>> = self.0.words().skip_while(|w| w.text != "is").collect();
        (words.len() == 3).then(|| words[1])
    }
}

impl<'a> ImplicitMember<'a> {
    /// The member's name, after the dot.
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().next()
    }
}

impl<'a> FieldExpr<'a> {
    pub fn base(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn name(&self) -> Option<Name<'a>> {
        last_word(self.0)
    }
}

impl<'a> MapOf<'a> {
    pub fn base(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }
}

impl<'a> IndexExpr<'a> {
    pub fn base(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn index(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 1)
    }
}

/// The arguments under an `Args` child of `n`.
pub fn args_of<'a>(n: Node<'a>) -> impl Iterator<Item = Arg<'a>> + 'a {
    n.child(NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(Arg::cast))
}

impl<'a> CallExpr<'a> {
    pub fn callee(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn args(&self) -> impl Iterator<Item = Arg<'a>> + 'a {
        args_of(self.0)
    }
}

impl<'a> Arg<'a> {
    /// The label, in `label: value`.
    pub fn label(&self) -> Option<Name<'a>> {
        let mut toks = self.0.tokens();
        let first = toks.next()?;
        (first.kind == TokenKind::Ident && toks.next()?.kind == TokenKind::Colon).then(|| Name {
            text: first.text(self.0.source),
            token: first,
        })
    }

    /// `&place`: an `inout` argument.
    pub fn is_ref(&self) -> bool {
        self.0.has_token(TokenKind::Amp)
    }

    pub fn value(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn place(&self) -> Option<Place<'a>> {
        self.0.child(NodeKind::Place).map(Place)
    }
}

impl<'a> ParenExpr<'a> {
    pub fn inner(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }
}

impl<'a> TupleExpr<'a> {
    pub fn items(&self) -> impl Iterator<Item = Expr<'a>> + 'a {
        exprs_of(self.0)
    }
}

impl<'a> ListExpr<'a> {
    pub fn items(&self) -> impl Iterator<Item = Expr<'a>> + 'a {
        exprs_of(self.0)
    }
}

impl<'a> IfExpr<'a> {
    pub fn cond(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, if self.value_first() { 1 } else { 0 })
    }

    pub fn then_value(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, if self.value_first() { 0 } else { 1 })
    }

    /// Whether this is Python's `a if c else b`, recovered under
    /// D-COND-SPELLING, which writes the value before the condition. It
    /// opens with its value where the other spellings open with `if` or
    /// with the condition (`c ? a : b`), and holds an `if` of its own.
    fn value_first(&self) -> bool {
        let opens_with_node = matches!(self.0.elements().next(), Some(Element::Node(_)));
        opens_with_node && self.0.has_word("if")
    }

    /// The else value: an expression, or a nested `if` expression.
    pub fn else_value(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 2)
    }
}

impl<'a> SpawnExpr<'a> {
    /// The spawned kind.
    pub fn kind_name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn args(&self) -> impl Iterator<Item = Arg<'a>> + 'a {
        args_of(self.0)
    }

    /// The pool, in `spawn K in pool`.
    pub fn pool(&self) -> Option<Name<'a>> {
        let mut words = self.0.words().skip(2);
        words.next().filter(|w| w.text == "in")?;
        words.next()
    }
}

impl<'a> AwaitExpr<'a> {
    /// What is awaited: the expression of the wait form, usually a call.
    pub fn awaited(&self) -> Option<Expr<'a>> {
        self.0
            .child(NodeKind::WaitExpr)
            .and_then(|w| exprs_of(w).next())
    }
}
