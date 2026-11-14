//! The Core's expressions, places and arguments (design part 12 ▸ The core
//! language): names and literals as written, no sugar, an origin on every
//! node. Written types stay CST views, which the elaborator resolves.

use ldh_ir::ast::{Origin, Span};
use ldh_syntax::ast::{BinOp, CastKind, LitKind, Name, Node, TypeRef, UnOp};

/// A hidden local the desugarer introduced, numbered per body from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Temp(pub u32);

/// A name as written, with its token's span: a token is no CST node, so
/// it has a span and no origin.
#[derive(Clone, Copy)]
pub(crate) struct Ident<'a> {
    pub text: &'a str,
    pub span: Span,
}

pub(crate) struct Expr<'a> {
    pub kind: ExprKind<'a>,
    pub origin: Origin,
}

/// A folded constant's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Folded {
    /// Folded from integer literals alone.
    Int(i64),
    /// Exact, a fixed-point literal among its operands.
    Fixed(super::elab::exact::Ratio),
}

pub(crate) enum ExprKind<'a> {
    /// A literal as written; a string here has no holes.
    Lit(LitKind, &'a str),
    /// An untyped top-level `let`'s value at a use, folded exactly from
    /// literals and other such `let`s (04:82; rulings ▸ Fifty-sixth round
    /// 2): a literal with no text of its own.
    Folded(Folded),
    /// A string with holes, each with its format as written.
    Template(Vec<TemplatePart<'a>>),
    Name(&'a str),
    /// A built-in the desugarer named (`min` and `max` from `clamp`): it
    /// means the built-in whatever a local of its name hides.
    Builtin(&'static str),
    /// A hidden local's read.
    Temp(Temp),
    Field(Box<Expr<'a>>, Ident<'a>),
    /// `e?.f`.
    OptField(Box<Expr<'a>>, Ident<'a>),
    Index(Box<Expr<'a>>, Box<Expr<'a>>),
    /// `map NAME[n]`'s `map NAME` and other `map` forms, read as written.
    MapOf(Box<Expr<'a>>),
    /// The scene's `map`.
    SceneMap,
    Coalesce(Box<Expr<'a>>, Box<Expr<'a>>),
    Unary(UnOp, Box<Expr<'a>>),
    Binary(BinOp, Box<Expr<'a>>, Box<Expr<'a>>),
    Cast(CastKind, Box<Expr<'a>>, Option<TypeRef<'a>>),
    /// `x is .V` or `x is U.V`.
    Is {
        subject: Box<Expr<'a>>,
        union: Option<Ident<'a>>,
        variant: Option<Ident<'a>>,
    },
    If(Box<Expr<'a>>, Box<Expr<'a>>, Box<Expr<'a>>),
    Call(Box<Call<'a>>),
    /// A tuple: a `v2` or `vel2` construction once its expected type is
    /// known (part 12 ▸ The sugar table, an elaboration row).
    Tuple(Vec<Expr<'a>>),
    List(Vec<Expr<'a>>),
    /// `[for i in lo..hi: e]`.
    Rule {
        binder: Option<Ident<'a>>,
        lo: Box<Expr<'a>>,
        hi: Box<Expr<'a>>,
        body: Box<Expr<'a>>,
    },
    /// `.member`, typed against the expected type.
    Member(Option<Ident<'a>>),
    Spawn(Box<Spawn<'a>>),
    /// `await` of a call, `say`, `fade`, `menu` or `dialog`.
    Await(Box<Wait<'a>>),
    /// An expression nested past the checker's depth limit (expr.rs ▸
    /// MAX_EXPR_DEPTH), not desugared: the elaborator reports it as
    /// D-NESTING-TOO-DEEP, as today's checker does, and types it no
    /// further.
    TooDeep,
    /// A part the source does not complete (a recovered tree): the
    /// desugarer keeps going, and the parser has reported it.
    Missing,
}

pub(crate) enum TemplatePart<'a> {
    Text(&'a str),
    Hole {
        expr: Option<Expr<'a>>,
        format: Option<&'a str>,
    },
}

/// What an `await` waits on: a task call, or one of the presentation
/// waits, read through its CST node with its operands desugared.
pub(crate) enum Wait<'a> {
    Call(Call<'a>),
    Form {
        node: Node<'a>,
        operands: Vec<Expr<'a>>,
    },
}

/// The callee of a call: an expression, or the place a call statement
/// names (`a.b.f(x)`; `r?.push(x)` names `%0.push` inside its chain's
/// `if let`).
pub(crate) enum Callee<'a> {
    Expr(Box<Expr<'a>>),
    Place(Place<'a>),
}

impl Callee<'_> {
    /// Whether this is a variant's implicit `.V`, as in `.V(…)`.
    pub fn is_variant(&self) -> bool {
        matches!(self, Callee::Expr(e) if matches!(e.kind, ExprKind::Member(_)))
    }

    /// Whether this names `rand`: the built-in, or a stream's `bag.rand`
    /// (04 ▸ 6, `rand` streams), whose bounds are typed alike. By its
    /// words: a `.rand` of anything but an `rng` is refused where it is
    /// typed.
    pub fn is_rand(&self) -> bool {
        let stream = |base: &Expr<'_>, m: Ident<'_>| {
            m.text == "rand" && matches!(base.kind, ExprKind::Name(_))
        };
        match self {
            Callee::Expr(e) => match &e.kind {
                ExprKind::Name("rand") | ExprKind::Builtin("rand") => true,
                ExprKind::Field(base, m) => stream(base, *m),
                _ => false,
            },
            Callee::Place(p) => match (p.base, p.segs.as_slice()) {
                (PlaceBase::Name(id), []) => id.text == "rand",
                (PlaceBase::Name(_), [Seg::Field(m)]) => m.text == "rand",
                _ => false,
            },
        }
    }
}

/// A call with its arguments in parameter order (part 12 ▸ The sugar
/// table): a left-out argument is its default's reference. Where the
/// callee's parameters are not known here (a local, a built-in without a
/// fixed signature, a member of an unembedded module, a variant), the
/// arguments stay as written, labels included, in `args` as `Written`.
pub(crate) struct Call<'a> {
    pub callee: Callee<'a>,
    /// The name the callee's messages use (`take`, `racer.step`), when the
    /// desugarer knew its parameters.
    pub name: Option<String>,
    pub args: Vec<Arg<'a>>,
    /// Arguments that bind no parameter (after a labeled one, a parameter
    /// bound twice, a label naming none, one too many), kept so the
    /// elaborator still types each value; their errors are reported.
    pub unbound: Vec<Arg<'a>>,
    pub origin: Origin,
}

pub(crate) enum Arg<'a> {
    Value(Expr<'a>),
    /// `&place`, an `inout` argument.
    Ref(Place<'a>),
    /// The default of parameter `param` of `callee`, for an argument left
    /// out; its origin is hidden (`Hidden::DefaultRef`).
    Default {
        callee: String,
        param: &'a str,
        origin: Origin,
    },
    /// A parameter with no default that no argument binds (D-ARG-COUNT,
    /// already reported).
    Missing {
        param: &'a str,
    },
    /// An argument as written, where no parameter list is known.
    Written {
        label: Option<Ident<'a>>,
        value: Box<Arg<'a>>,
    },
}

/// `spawn K(…) in pool`: its written arguments in written order, each
/// resolved to its field; no field is filled in (part 12 ▸ The sugar table:
/// the spawn evaluates every default itself, 04:36).
pub(crate) struct Spawn<'a> {
    pub kind: Option<Ident<'a>>,
    pub args: Vec<SpawnArg<'a>>,
    pub pool: Option<Ident<'a>>,
    pub origin: Origin,
}

pub(crate) struct SpawnArg<'a> {
    /// The field it sets; None when it binds none (its error reported).
    pub field: Option<&'a str>,
    pub label: Option<Ident<'a>>,
    pub value: Arg<'a>,
}

/// An assignable path. Its origin is the CST `Place`'s, or a hidden one
/// for a place the desugarer made.
pub(crate) struct Place<'a> {
    pub base: PlaceBase<'a>,
    pub segs: Vec<Seg<'a>>,
    pub origin: Origin,
}

#[derive(Clone, Copy)]
pub(crate) enum PlaceBase<'a> {
    Name(Ident<'a>),
    Temp(Temp),
    /// A place whose base did not parse.
    Missing,
}

pub(crate) enum Seg<'a> {
    Field(Ident<'a>),
    /// `?.f`: only in a lent place (`&b?.hp`, which typing refuses,
    /// D-OPTIONAL-RESULT) or an awaited call's callee; a write, a test's
    /// `set` and a call statement through a chain are an `if let` by then
    /// (desugar/chain_write.rs).
    OptField(Ident<'a>),
    Index(Expr<'a>),
}

impl<'a> Ident<'a> {
    pub fn of(name: Name<'a>) -> Self {
        Ident {
            text: name.text,
            span: Span {
                start: name.token.start as u32,
                end: name.token.end() as u32,
            },
        }
    }
}

impl<'a> Expr<'a> {
    pub fn new(kind: ExprKind<'a>, origin: Origin) -> Self {
        Expr { kind, origin }
    }
}
