//! The desugarer: CST to Core, applying every row of design part 12 ▸ The
//! sugar table, with an origin on every node. It reports what only the
//! surface can see: D-ARG-ORDER, D-ARG-TWICE, D-ARG-COUNT, a label naming no
//! parameter, and a destructuring's component count, worded as today's
//! checker words them.
//!
//! It resolves no name. It keeps a set of the local names in scope only to
//! tell whether a callee or a top-level constant's name is hidden by a
//! local or an owner's field, as today's checker asks before it reads a
//! callee's parameters (args.rs ▸ params_of) or a constant.
//!
//! The walk over expressions recurses once per nesting level; its frames
//! are kept small, and each arm that does more than forward calls an
//! out-of-line helper (project/gotchas.md, the stack entries).

mod args;
mod assign;
mod binding;
mod chain_write;
mod expr;
mod items;
mod stmt;

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{CstKind, FileId, Hidden, Origin, Span};
use ldh_syntax::Parse;
use ldh_syntax::ast::Node;

use crate::symbols::Symbols;

use super::stmt::Program;
use super::tree::Temp;

/// An untyped top-level `let` whose value is a literal: its uses become
/// that literal (part 12 ▸ The sugar table, 04:82).
#[derive(Clone, Copy)]
pub(super) struct Constant<'a> {
    pub value: ldh_syntax::ast::Literal<'a>,
    pub negated: bool,
}

/// Whose fields a bare name may mean.
#[derive(Clone, Copy)]
pub(super) enum OwnerCtx<'a> {
    None,
    Actor(&'a str),
    Scene(&'a str),
}

/// The local names in scope, each scope's names kept to pop them: a count
/// per name, so a lookup and a bind cost one hash, never a scan.
#[derive(Default)]
pub(super) struct Scopes<'a> {
    live: HashMap<&'a str, u32>,
    stack: Vec<Vec<&'a str>>,
}

impl<'a> Scopes<'a> {
    pub fn push(&mut self) {
        self.stack.push(Vec::new());
    }

    pub fn pop(&mut self) {
        for n in self.stack.pop().unwrap_or_default() {
            if let Some(c) = self.live.get_mut(n) {
                *c -= 1;
                if *c == 0 {
                    self.live.remove(n);
                }
            }
        }
    }

    pub fn bind(&mut self, name: &'a str) {
        if name == "_" {
            return;
        }
        if let Some(top) = self.stack.last_mut() {
            top.push(name);
            *self.live.entry(name).or_insert(0) += 1;
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.live.contains_key(name)
    }

    pub fn clear(&mut self) {
        self.live.clear();
        self.stack.clear();
    }
}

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
}

/// The Core of a program's `files`, and the desugarer's diagnostics.
pub(crate) fn desugar<'a>(
    files: &'a [Parse],
    syms: &Symbols<'a>,
) -> (Program<'a>, Vec<Diagnostic>) {
    let constants = items::constants(files);
    let mut diags = Vec::new();
    let mut program = Program { files: Vec::new() };
    for (i, parse) in files.iter().enumerate() {
        let mut d = Desugarer {
            syms,
            parse,
            file: FileId(i as u32),
            label: String::new(),
            owner: OwnerCtx::None,
            scopes: Scopes::default(),
            constants: &constants,
            next_temp: 0,
            depth: 0,
            diags: &mut diags,
        };
        let items = parse.file().items().map(|it| d.item(&it)).collect();
        program.files.push(items);
    }
    (program, diags)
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
    /// which hide a top-level declaration of that name.
    pub fn hidden_by_local(&self, name: &str) -> bool {
        if self.scopes.has(name) {
            return true;
        }
        let fields = match self.owner {
            OwnerCtx::Actor(k) => self.syms.kinds.get(k).map(|s| &s.fields),
            OwnerCtx::Scene(s) => self.syms.scenes.get(s),
            OwnerCtx::None => None,
        };
        fields.is_some_and(|fs| fs.iter().any(|f| f.name == name))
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
