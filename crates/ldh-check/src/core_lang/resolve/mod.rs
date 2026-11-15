//! Name resolution over Core (design part 12 ▸ The typed AST, guarantee
//! 3): the elaborator's own scopes and slots, for locals (the desugarer's
//! hidden temporaries included), parameters, owner fields, root `Actor`
//! fields, top-level declarations and built-ins, with today's shadowing
//! and visibility rules and name diagnostics (check.rs ▸ bind, expr.rs ▸
//! name_value, write.rs ▸ place, args/expr.rs ▸ call).
//!
//! Member names (`e.f`) are not resolved here: they need the receiver's
//! type. For each Core node with a CST counterpart it records the
//! `resolutions` entry the CST passes read (program.rs; core_lang::tables);
//! a hidden node writes nothing there, though its resolution is kept in
//! [`Resolved::names`].
//!
//! The walk over expressions recurses once per nesting level, bounded by
//! the desugarer's depth limit; a binary operator's left spine is walked by
//! a loop, as the desugarer builds it.

mod bind;
mod drift;
mod expr;
mod forms;
mod items;
mod names;
mod shadows_frame;
mod stmt;

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{CstKey, Origin, Span};
use ldh_syntax::Parse;

use crate::program::Resolution;
use crate::symbols::{Def, Symbols};

use super::scope::{OwnerCtx, Scopes};
use super::stmt::Program;
use super::tree::Temp;

/// A local's place in its item's frame, numbered per item from 0 in the
/// order bound; a hidden temporary takes one as a named local does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Slot(pub u32);

/// What a name resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Res {
    Local(Slot),
    /// A parameter of the enclosing callable, by its index.
    Param(u32),
    /// A desugarer's hidden local.
    Temp(Slot),
    OwnerField,
    /// A field of the root protocol `Actor` of the enclosing actor.
    ActorField,
    /// `self` in an actor.
    SelfActor,
    Item(Def),
    Builtin,
    /// Not found; D-UNKNOWN-NAME is reported, unless it was elsewhere.
    Unknown,
}

impl Res {
    /// The `resolutions` entry today's checker records for it.
    pub fn entry(self) -> Option<Resolution> {
        Some(match self {
            Res::Local(_) => Resolution::Local,
            Res::Param(_) => Resolution::Param,
            Res::OwnerField => Resolution::OwnerField,
            Res::ActorField => Resolution::ActorField,
            Res::SelfActor | Res::Builtin => Resolution::Builtin,
            Res::Item(d) => Resolution::Item(d),
            // A hidden local has no CST name; a place through one with
            // the CST place's origin (a write through a chain) records
            // its written root instead (expr.rs ▸ place).
            Res::Temp(_) | Res::Unknown => return None,
        })
    }

    /// Whether it is a local or an owner's field, which hide a declaration
    /// of the name (scope.rs ▸ hides_declaration).
    pub fn hides(self) -> bool {
        matches!(
            self,
            Res::Local(_) | Res::Param(_) | Res::Temp(_) | Res::OwnerField
        )
    }
}

/// How a local was bound, which the shadowing diagnostics word and the
/// write rules (a later leaf) read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Let,
    Var,
    Param {
        index: u32,
        inout: bool,
        /// Written `pool P` (03 ▸ Pool parameters), which a protocol may be
        /// spawned into.
        pool: bool,
    },
    /// A binder of `on Event(…)`.
    Binder,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Local {
    pub kind: LocalKind,
    pub slot: Slot,
}

impl Local {
    fn res(self) -> Res {
        match self.kind {
            LocalKind::Param { index, .. } => Res::Param(index),
            _ => Res::Local(self.slot),
        }
    }
}

/// One resolved name: its text, the node's origin and what it names.
pub(crate) struct Named<'a> {
    pub text: std::borrow::Cow<'a, str>,
    pub origin: Origin,
    pub res: Res,
}

/// What the resolver gives for a program.
#[derive(Default)]
pub(crate) struct Resolved<'a> {
    /// The `resolutions` entries, by CST node.
    pub table: HashMap<CstKey, Resolution>,
    /// Every name resolved, hidden ones included, in walk order.
    pub names: Vec<Named<'a>>,
    pub diags: Vec<Diagnostic>,
    /// Those of `diags` from checks moved here from the walk over the CST
    /// (bind.rs ▸ undeclared_qualifier): kept whatever else is reported
    /// (owners.rs ▸ merge).
    pub kept: Vec<Diagnostic>,
    /// Disagreements with a decision the desugarer made (drift.rs).
    pub drift: Vec<String>,
    /// Each binder's slot, by its name's (file, start, end): a token has
    /// no CST node, so the elaborator finds a `let`, `for`, `match`,
    /// clause or handler binder's slot here (parameters go by index).
    pub binders: HashMap<(u32, u32, u32), Slot>,
    /// Each hidden local's slot, by (file, its item's start, temporary):
    /// temporaries are numbered per item.
    pub temps: HashMap<(u32, u32, u32), Slot>,
    /// How many slots each item's frame uses, by (file, item start).
    pub item_slots: HashMap<(u32, u32), u32>,
}

pub(crate) struct Resolver<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub parse: &'a Parse,
    /// The item a diagnostic names, as today's checker words it.
    pub label: String,
    pub owner: OwnerCtx<'a>,
    pub scopes: Scopes<'a, Local>,
    pub temps: HashMap<Temp, Slot>,
    /// What the written name a hidden local reads through resolves to,
    /// for a link of a chain write: `b` of `b?.hp = 1` (bind.rs ▸
    /// temp_root).
    pub temp_roots: HashMap<Temp, Res>,
    pub next_slot: u32,
    /// The file being resolved, and the start of the item being resolved:
    /// the keys of [`Resolved::binders`] and [`Resolved::temps`].
    pub file: u32,
    pub item_start: u32,
    /// Slots a guard's binders take again when rebound after its `else`.
    pub reuse: std::collections::VecDeque<Slot>,
    /// While a guard's clause binds its names in the clause's own scope:
    /// [`Resolver::bind`] judges them only when the guard binds them again
    /// in the enclosing block (stmt.rs ▸ rebind), where they live.
    pub clause_binding: bool,
    /// The untyped top-level `let`s the desugarer inlines (drift.rs).
    pub constants: &'s HashSet<&'a str>,
    /// Where each D-UNKNOWN-NAME reported in this file starts: a compound
    /// assignment's place is resolved as its write and again as its read
    /// (`reg.scx += 1` is `reg.scx = reg.scx + 1`), the read's base spanning
    /// the whole place, so one name written once is reported once (review
    /// rv60 S3). Two names never start at one offset.
    pub unknown_at: HashSet<u32>,
    /// Each (actor, name) L-SHADOWS-FRAME has named (shadows_frame.rs).
    pub shadowed_frames: HashSet<(&'a str, String)>,
    pub out: &'s mut Resolved<'a>,
}

/// Resolves every name of `program`, the Core of `files`.
pub(crate) fn resolve<'a>(
    files: &'a [Parse],
    syms: &Symbols<'a>,
    program: &Program<'a>,
) -> Resolved<'a> {
    resolve_at(files, syms, program, 0)
}

/// Resolves the Core of `files` as files `first..` of a larger list (a
/// std module's file, desugar/mod.rs ▸ desugar_at).
pub(crate) fn resolve_at<'a>(
    files: &'a [Parse],
    syms: &Symbols<'a>,
    program: &Program<'a>,
    first: u32,
) -> Resolved<'a> {
    let constants = super::desugar::constant_names(files);
    let mut out = Resolved::default();
    // A top-level name declared again is D-MEMBER-TWICE at the later
    // (declared_twice.rs), and the symbols hold the first's members, so
    // the later's own names would read as undeclared: its body is
    // resolved quietly (rulings ▸ Fifty-eighth round: one fault, one
    // error; review rv19 L2). Only a declaration counts: `start S` or
    // `tileprops T` reuses a name without declaring it (review rv89 F1).
    // Not the symbols' refusal, which a declaration named like a `use`'s
    // reach also gets: that body is read against no other declaration.
    let mut declared: HashSet<&str> = HashSet::new();
    for (i, (parse, items)) in files.iter().zip(&program.files).enumerate() {
        let file = first as usize + i;
        // The file's own view of the uses (use_scope.rs), as today's
        // checker walks it.
        let own = crate::use_scope::file_symbols(syms, files, i);
        let syms = own.as_deref().unwrap_or(syms);
        let mut r = Resolver {
            syms,
            parse,
            label: String::new(),
            owner: OwnerCtx::None,
            scopes: Scopes::default(),
            temps: HashMap::new(),
            temp_roots: HashMap::new(),
            next_slot: 0,
            file: file as u32,
            item_start: 0,
            reuse: Default::default(),
            clause_binding: false,
            constants: &constants,
            unknown_at: HashSet::new(),
            shadowed_frames: HashSet::new(),
            out: &mut out,
        };
        // The Core holds one item per CST item, in order (desugar/mod.rs).
        for (cst, item) in parse.file().items().zip(items) {
            let mut again = false;
            for name in crate::symbols::declared_names(&cst) {
                again |= !declared.insert(name.text);
            }
            let (diags, kept) = (r.out.diags.len(), r.out.kept.len());
            r.item(item);
            if again {
                r.out.diags.truncate(diags);
                r.out.kept.truncate(kept);
            }
            let key = (r.file, r.item_start);
            r.out.item_slots.insert(key, r.next_slot);
        }
    }
    out
}

impl<'a> Resolver<'a, '_> {
    /// Records that the node at `origin`, named `text`, resolves to `res`.
    pub fn record(&mut self, text: impl Into<std::borrow::Cow<'a, str>>, origin: Origin, res: Res) {
        if let (Some(key), Some(entry)) = (origin.cst_key(), res.entry()) {
            self.out.table.insert(key, entry);
        }
        self.out.names.push(Named {
            text: text.into(),
            origin,
            res,
        });
    }

    pub fn slot(&mut self) -> Slot {
        let s = Slot(self.next_slot);
        self.next_slot += 1;
        s
    }

    /// `code` over `span` with 08's first wording, naming the item.
    pub fn report(&mut self, code: Code, span: Span, args: &[(&str, &str)]) {
        let d = Diagnostic::from_catalog(code, self.span(span), args)
            .expect("08's template, filled with its holes");
        self.push(d);
    }

    pub fn span(&self, s: Span) -> ldh_diag::Span {
        self.parse.span(s.start as usize, s.end as usize)
    }

    /// Pushes `d`, naming the item as today's checker does.
    pub fn push(&mut self, d: Diagnostic) {
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// D-UNKNOWN-NAME for `name` at `span`, with the declared and local
    /// names nearest in spelling, worded as nearest.rs words it.
    pub fn unknown(&mut self, name: &str, span: Span) {
        if !self.unknown_at.insert(span.start) {
            return;
        }
        let d = self.unknown_diagnostic(name, span);
        self.push(d);
    }

    /// [`Self::unknown`]'s diagnostic for `name` at `span`, not yet
    /// naming the item.
    pub fn unknown_diagnostic(&self, name: &str, span: Span) -> Diagnostic {
        let candidates = self.syms.defs.keys().copied().chain(self.scopes.names());
        let nearest = crate::nearest::closest(name, candidates).join(", ");
        let d = if nearest.is_empty() {
            Diagnostic::from_catalog_also(Code::UnknownName, self.span(span), &[("name", name)])
                .expect("08's second wording for D-UNKNOWN-NAME")
        } else {
            Diagnostic::from_catalog(
                Code::UnknownName,
                self.span(span),
                &[("name", name), ("nearest", &nearest)],
            )
            .expect("08's template for D-UNKNOWN-NAME")
        };
        // A name a `use` would declare, as nearest.rs ▸ report_unknown.
        match self.syms.missing_use(name) {
            Some(line) => crate::nearest::missing_use_fix(d, self.parse, &line),
            None => d,
        }
    }
}
