//! The desugarer: CST to Core, applying every row of design part 12 ▸ The
//! sugar table, with an origin on every node. It reports what only the
//! surface can see: D-ARG-ORDER, D-ARG-TWICE, D-ARG-COUNT, a label naming no
//! parameter, and a destructuring's component count, worded as today's
//! checker words them.
//!
//! It resolves no name. It keeps the local names in scope, in the scope
//! stack the resolver uses (core_lang/scope.rs), only to tell whether a
//! callee or a top-level constant's name is hidden by a local or an owner's
//! field, as today's checker asks before it reads a callee's parameters
//! (args.rs ▸ params_of) or a constant. The resolver checks each such
//! decision against its own resolution (core_lang/resolve/drift.rs).
//!
//! The walk over expressions recurses once per nesting level; its frames
//! are kept small, and each arm that does more than forward calls an
//! out-of-line helper (project/gotchas.md, the stack entries).

mod args;
mod assign;
mod binding;
mod chain_write;
mod expr;
mod fixed_fold;
mod items;
mod stmt;
mod tables;

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{CstKind, FileId, Hidden, Origin, Span};
use ldh_syntax::Parse;
use ldh_syntax::ast::Node;

use crate::symbols::Symbols;

use super::stmt::Program;
use super::tree::Temp;

/// An untyped top-level `let` whose uses become its value (part 12 ▸ The
/// sugar table, 04:82).
#[derive(Clone, Copy)]
pub(super) enum Constant<'a> {
    /// Folded exactly from literals and other such `let`s (rulings ▸
    /// Fifty-sixth round 2; fixed_fold.rs for a fixed-point one).
    Folded(super::tree::Folded),
    /// One literal, negated or not.
    Literal {
        value: ldh_syntax::ast::Literal<'a>,
        negated: bool,
    },
}

pub(super) use super::scope::OwnerCtx;

/// The local names in scope: the shared scope stack (core_lang/scope.rs),
/// holding nothing but the names.
pub(super) type Scopes<'a> = super::scope::Scopes<'a, ()>;

pub(super) struct Desugarer<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub parse: &'a Parse,
    pub file: FileId,
    /// The item a diagnostic names, as today's checker words it.
    pub label: String,
    pub owner: OwnerCtx<'a>,
    pub scopes: Scopes<'a>,
    pub constants: &'s HashMap<&'a str, Constant<'a>>,
    pub next_temp: u32,
    /// How deep the expression being desugared is.
    pub depth: usize,
    pub diags: &'s mut Vec<Diagnostic>,
    /// The program's [`Program::parens`], filled as parentheses are dropped.
    pub parens: &'s mut super::stmt::Parens,
}

/// The Core of a program's `files`, and the desugarer's diagnostics.
pub(crate) fn desugar<'a>(
    files: &'a [Parse],
    syms: &Symbols<'a>,
) -> (Program<'a>, Vec<Diagnostic>) {
    desugar_at(files, syms, 0)
}

/// The Core of `files` as files `first..` of a larger list: a std module's
/// file, numbered after the program's (std_merge.rs).
pub(crate) fn desugar_at<'a>(
    files: &'a [Parse],
    syms: &Symbols<'a>,
    first: u32,
) -> (Program<'a>, Vec<Diagnostic>) {
    let constants = items::constants(files);
    let mut diags = Vec::new();
    let mut program = Program {
        files: Vec::new(),
        parens: Default::default(),
    };
    for (i, parse) in files.iter().enumerate() {
        let mut d = Desugarer {
            syms,
            parse,
            file: FileId(first + i as u32),
            label: String::new(),
            owner: OwnerCtx::None,
            scopes: Scopes::default(),
            constants: &constants,
            next_temp: 0,
            depth: 0,
            diags: &mut diags,
            parens: &mut program.parens,
        };
        let items = parse.file().items().map(|it| d.item(&it)).collect();
        program.files.push(items);
    }
    (program, diags)
}

/// The names of the untyped top-level `let`s whose uses become their
/// value, for the resolver to check each use against (resolve/drift.rs).
pub(in crate::core_lang) fn constant_names(files: &[Parse]) -> std::collections::HashSet<&str> {
    items::constants(files).into_keys().collect()
}

/// The arguments under `n`'s `Args` child, as ldh-syntax's own `args_of`
/// reads them.
pub(super) fn args_of(n: Node<'_>) -> Vec<ldh_syntax::ast::Arg<'_>> {
    n.child(ldh_syntax::NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(ldh_syntax::ast::Arg::cast))
        .collect()
}

pub(super) fn span_of(n: Node<'_>) -> Span {
    let (start, end) = n.range();
    Span {
        start: start as u32,
        end: end as u32,
    }
}

impl<'a> Desugarer<'a, '_> {
    /// The origin of a node standing for CST node `n`.
    pub fn at(&self, n: Node<'_>) -> Origin {
        Origin::cst(self.file, span_of(n), CstKind(n.kind() as u16))
    }

    /// A hidden node made from the text of `n`.
    pub fn hidden(&self, n: Node<'_>, why: Hidden) -> Origin {
        Origin::hidden(self.file, span_of(n), why)
    }

    pub fn temp(&mut self) -> Temp {
        let t = Temp(self.next_temp);
        self.next_temp += 1;
        t
    }

    /// Whether bare `name` is a local or a field of the enclosing owner,
    /// which hide a top-level declaration of that name (core_lang/scope.rs).
    pub fn hidden_by_local(&self, name: &str) -> bool {
        super::scope::hides_declaration(&self.scopes, self.syms, self.owner, name)
    }

    /// Whether bare `name`, read as a value (or as a field read's base),
    /// means something nearer than a top-level constant
    /// (core_lang/scope.rs ▸ hides_value).
    pub fn hides_constant(&self, name: &str, field_base: bool) -> bool {
        super::scope::hides_value(&self.scopes, self.syms, self.owner, name, field_base)
    }

    /// `code` over `start..end` with 08's first wording, naming the item.
    pub fn report(&mut self, code: Code, start: usize, end: usize, args: &[(&str, &str)]) {
        let d = Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes");
        self.push(d);
    }

    /// Pushes `d`, naming the item as today's checker does.
    pub fn push(&mut self, d: Diagnostic) {
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.diags.push(d);
    }
}
