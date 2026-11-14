//! The checked program: the declarations, the type of every expression and
//! what every name resolves to, keyed by syntax node, for the passes that
//! follow (effects and CFG checks, the interpreter, lowering) to annotate
//! further.

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, Parse};

use crate::effects::EffectFacts;
use crate::symbols::Def;
pub use crate::symbols::Symbols;
use crate::ty::Ty;

/// A syntax node's identity: its file (an index into the checked files),
/// byte range and kind. Stable for a given parse, so a later pass walking
/// the same trees finds what this one recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeKey {
    pub file: usize,
    pub start: usize,
    pub end: usize,
    pub kind: NodeKind,
}

impl NodeKey {
    pub fn of(file: usize, node: Node<'_>) -> Self {
        let (start, end) = node.range();
        NodeKey {
            file,
            start,
            end,
            kind: node.kind(),
        }
    }
}

/// What a name in an expression refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// A `let`, `var` or pattern binder in a body.
    Local,
    /// A parameter of the enclosing callable.
    Param,
    /// A field of the enclosing actor or scene, named bare.
    OwnerField,
    /// A field of the root protocol `Actor` (`pos`, `flip`, …) of the
    /// enclosing actor.
    ActorField,
    /// A top-level declaration.
    Item(Def),
    /// A name the language supplies (`held`, `ticks`, `abs`, …).
    Builtin,
}

/// The resolved, typed program.
pub struct CheckedProgram<'a> {
    pub files: &'a [Parse],
    pub symbols: Symbols<'a>,
    /// The type of every expression the checker typed, and of each
    /// `Place`'s base where the checker knows it (keyed by the place, as
    /// its resolution is).
    pub expr_types: HashMap<NodeKey, Ty>,
    /// What each name reference (a `NameRef`, or a `Place` by its base)
    /// resolves to.
    pub resolutions: HashMap<NodeKey, Resolution>,
    /// Each field read `expr_types` records as Unknown because it reads
    /// through a name an `if let` or `guard let` narrowed, or through such
    /// a read (core_lang::tables): the flow walk reads its type from that
    /// name (unwrapped_chain.rs). Any other Unknown is poison under an
    /// error already reported.
    pub narrowed_links: HashSet<NodeKey>,
    /// The calls D-EXCLUSIVITY refused for overlapping arguments, an
    /// `inout` or written actor argument beside another (exclusivity.rs).
    /// A call gets one D-EXCLUSIVITY, so the by-value rule
    /// (effects/by_value.rs) leaves these to it.
    pub exclusive_calls: HashSet<NodeKey>,
    /// Each named optional reference (a local, a parameter, a field or a
    /// top-level `var`) passed or stored where a plain reference is
    /// expected, by its node: D-OPTIONAL-UNCHECKED where the flow walk finds
    /// it not unwrapped (rulings ▸ Seventy-eighth round 2). Today's typing
    /// fills it, since it types an unwrapped name as the optional still;
    /// the elaborator, whose unwrapped name is a plain reference, judges
    /// the rest itself (elab/fit_typed.rs).
    pub optional_passed: HashSet<NodeKey>,
    /// Every body's writes, reads and waits (part 2).
    pub effects: EffectFacts,
    /// Each event's payload types, by name, from its `emit`s
    /// (event_types.rs): the types its handlers' binders hold.
    pub event_types: HashMap<String, Vec<Ty>>,
}

impl CheckedProgram<'_> {
    /// The std module the program reaches as `name` (`platformer` for
    /// `use std.platformer`), when ldh-std embeds it.
    pub fn std_module(&self, name: &str) -> Option<&'static crate::StdModule> {
        self.symbols.std_module(name)
    }

    /// The std module whose file is `file` in the typed AST's origins,
    /// numbered after the program's files in the modules' order: its name
    /// (`platformer`) and its source.
    pub fn std_source(&self, file: ldh_ir::ast::FileId) -> Option<(&'static str, &'static str)> {
        let i = (file.0 as usize).checked_sub(self.files.len())?;
        let (_, m) = crate::core_lang::std_reached(&self.symbols)
            .into_iter()
            .nth(i)?;
        Some((m.module.name(), m.program.files[0].source()))
    }
}
