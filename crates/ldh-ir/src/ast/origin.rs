//! Where a node came from (design part 12 ▸ Origins and diagnostics): a
//! file, a byte range, the CST node it stands for or why it has none, and
//! the sugar that produced it. The Core tree and the typed AST share it.
//!
//! ldh-ir cannot name ldh-syntax's `NodeKind`, so a CST link carries the
//! kind's discriminant, [`CstKind`]: the checker writes
//! `CstKind(node.kind() as u16)`, and gets today's `NodeKey` back from
//! [`Origin::cst_key`] by mapping the number to its `NodeKind` (or by
//! comparing it with `node.kind() as u16` for the node at that range).

use std::fmt;

/// A source file: its position in the checker's list of parsed files, as
/// `NodeKey::file` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// A half-open byte range in a file, as `NodeKey`'s `start..end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

/// ldh-syntax's `NodeKind` of the node an origin stands for, as its
/// discriminant (`node.kind() as u16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CstKind(pub u16);

/// Why a node has no CST counterpart. It still has a span, the text it was
/// made from, for wording; it writes nothing to the CST passes' side tables
/// (part 12 ▸ The pipeline).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hidden {
    /// A local the desugarer introduced (`t` in `let t = e; x = x op t`,
    /// a destructuring's whole value).
    Temporary,
    /// The reference to a parameter's, field's or payload's default that
    /// fills an argument left out.
    DefaultRef,
    /// A conversion `fit` or `operands` inserted; its operand keeps the
    /// CST link, so the side tables record the operand's own type.
    Conversion,
    /// A second node made from one CST node: the read of `x` in the
    /// rewrite of `x op= e`, or a chain link tested before a write.
    Copy,
    /// The operator `x op e` of the rewrite of `x op= e`, made from the
    /// assignment's CST node. Its own reason, not a copy's, because
    /// `operands` widens a narrower integer `e` at it and at no other node
    /// (rulings ▸ Sixty-fourth round 1).
    CompoundOperator,
    /// A declaration the language implies: a root `Actor` field a kind
    /// does not write itself.
    Implied,
    /// The copy of an array a walk over it takes at its entry, which the
    /// walk then reads (the lowering's rewrite, ldh-lower for_arrays.rs;
    /// 04 ▸ 3, `for` over an array).
    Snapshot,
}

/// What an origin points back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Link {
    Cst(CstKind),
    Hidden(Hidden),
}

/// The sugar that produced a node: one variant per rewrite row of part 12
/// ▸ The sugar table. It chooses only wording, never a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sugar {
    /// `x op= e` with `e` pure.
    CompoundAssign,
    /// `x op= e` or `x = e` with `e` an `await`, spawn or `proc` call, its
    /// right side run first into a hidden local.
    EffectfulRight,
    /// A statement through a chain, one `if` with a `let` clause per link:
    /// a write `a?.b = e`, a test's `set a?.b = e`, or a call statement
    /// `a?.q.push(x)`.
    ChainWrite,
    /// `clamp(v, lo, hi)`, now `min(max(v, lo), hi)`.
    Clamp,
    /// `if let NAME`, the clause `let NAME = NAME`.
    UnwrapInPlace,
    /// `let P = e else { … }`, now a `guard`.
    LetElse,
    /// `let (a, b) = (x, y)`.
    Destructure,
    /// `let (a, b): v2 = e`.
    VectorDestructure,
    /// An untyped top-level `let K`, its literal at a use.
    Constant,
    /// An argument or construction field left out, filled by its default.
    Default,
    /// Labeled or reordered arguments put in parameter order.
    Labels,
    /// A spawn's labeled arguments, each resolved to its field.
    SpawnArgs,
    /// `loop { … }`, now `while true { … }`.
    Loop,
    /// A literal-only operation folded exactly (`abs(-3)`, `2 + 2`).
    Fold,
    /// `K.field` for a single actor, read through K's one live slot.
    SingleActor,
}

/// Where a node came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    pub file: FileId,
    pub span: Span,
    pub link: Link,
    pub sugar: Option<Sugar>,
}

/// The parts of ldh-check's `NodeKey`, with the kind as its discriminant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CstKey {
    pub file: usize,
    pub start: usize,
    pub end: usize,
    pub kind: CstKind,
}

impl Origin {
    /// A node standing for the CST node of `kind` at `span`.
    pub fn cst(file: FileId, span: Span, kind: CstKind) -> Self {
        Origin {
            file,
            span,
            link: Link::Cst(kind),
            sugar: None,
        }
    }

    /// A node with no CST counterpart, made from the text at `span`.
    pub fn hidden(file: FileId, span: Span, why: Hidden) -> Self {
        Origin {
            file,
            span,
            link: Link::Hidden(why),
            sugar: None,
        }
    }

    pub fn with_sugar(self, sugar: Sugar) -> Self {
        Origin {
            sugar: Some(sugar),
            ..self
        }
    }

    /// The `NodeKey` parts of the CST node this stands for; None for a
    /// hidden node, which writes nothing to the side tables.
    pub fn cst_key(&self) -> Option<CstKey> {
        match self.link {
            Link::Cst(kind) => Some(CstKey {
                file: self.file.0 as usize,
                start: self.span.start as usize,
                end: self.span.end as usize,
                kind,
            }),
            Link::Hidden(_) => None,
        }
    }
}

impl Hidden {
    /// The word the printers show for it (`temporary`).
    pub const fn word(self) -> &'static str {
        match self {
            Hidden::Temporary => "temporary",
            Hidden::DefaultRef => "default-ref",
            Hidden::Conversion => "conversion",
            Hidden::Copy => "copy",
            Hidden::CompoundOperator => "compound-operator",
            Hidden::Implied => "implied",
            Hidden::Snapshot => "snapshot",
        }
    }
}

impl Sugar {
    /// The word the printers show for it (`compound-assign`).
    pub const fn word(self) -> &'static str {
        match self {
            Sugar::CompoundAssign => "compound-assign",
            Sugar::EffectfulRight => "effectful-right",
            Sugar::ChainWrite => "chain-write",
            Sugar::Clamp => "clamp",
            Sugar::UnwrapInPlace => "unwrap-in-place",
            Sugar::LetElse => "let-else",
            Sugar::Destructure => "destructure",
            Sugar::VectorDestructure => "vector-destructure",
            Sugar::Constant => "constant",
            Sugar::Default => "default",
            Sugar::Labels => "labels",
            Sugar::SpawnArgs => "spawn-args",
            Sugar::Loop => "loop",
            Sugar::Fold => "fold",
            Sugar::SingleActor => "single-actor",
        }
    }
}

/// `f1:3..9 cst#12`, `f0:3..9 hidden temporary`, then ` from <sugar>`.
impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "f{}:{}..{} ",
            self.file.0, self.span.start, self.span.end
        )?;
        match self.link {
            Link::Cst(kind) => write!(f, "cst#{}", kind.0)?,
            Link::Hidden(why) => write!(f, "hidden {}", why.word())?,
        }
        if let Some(sugar) = self.sugar {
            write!(f, " from {}", sugar.word())?;
        }
        Ok(())
    }
}
