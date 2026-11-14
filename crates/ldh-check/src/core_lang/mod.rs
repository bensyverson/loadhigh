//! The core language (design part 12 ▸ The core language) and the
//! desugarer that makes it from the CST (▸ The sugar table). Private to
//! ldh-check: the elaborator (elab/, ▸ Typing) is its only reader.
//! [`crate::check`] elaborates a program with no error into the typed AST,
//! and every program under shadow mode (shadow.rs); [`debug`] is the test
//! hook.

mod desugar;
mod elab;
mod print;
mod print_stmt;
mod resolve;
pub(crate) mod scope;
// Fields the elaborator will read (later leaves); the desugarer only writes them.
#[allow(dead_code)]
pub(crate) mod stmt;
#[allow(dead_code)]
pub(crate) mod tree;

pub(crate) use desugar::desugar;

/// What elaborating a whole program gives the checker.
pub(crate) struct Elaborated {
    /// The typed AST, when nothing was refused.
    pub program: Option<ldh_ir::ast::Program>,
    /// The elaborator's own diagnostics.
    pub diags: Vec<ldh_diag::Diagnostic>,
}

/// What today's checker found that the elaborator weighs until the
/// cut-over.
#[derive(Clone, Copy)]
pub(crate) struct Today<'t> {
    /// Whether it gave no error.
    pub old_clean: bool,
    /// Its effect facts, which judge D-EXCLUSIVITY against a callee's own
    /// writes, for D-INOUT-UNMARKED's fix (elab/call_alias.rs).
    pub effects: &'t crate::effects::EffectFacts,
}

/// Elaborates `files` (design part 12), given what today's checker found.
pub(crate) fn elaborate(
    files: &[ldh_syntax::Parse],
    symbols: &crate::symbols::Symbols<'_>,
    today: Today<'_>,
) -> Elaborated {
    let e = elab::program::elaborate(files, symbols, today);
    Elaborated {
        program: e.program,
        diags: e.out.diags,
    }
}

/// The test hook: the Core of a program and the desugarer's diagnostics.
/// Hidden from the documentation, since the Core is not an interface.
#[doc(hidden)]
pub mod debug {
    use std::collections::HashMap;

    use ldh_diag::Diagnostic;
    use ldh_syntax::Parse;
    use ldh_syntax::ast::Node;

    use crate::symbols::Symbols;

    use super::print::Printer;

    pub use super::elab::Region;
    pub use super::elab::debug::{Probe, ProbeWant, probe, probe_in, probe_twice};
    pub use super::elab::debug_body::probe_body;
    pub use super::elab::debug_program::{ProgramProbe, elaborated};
    pub use crate::shadow::from_elaborator;

    /// The Core of `files`, printed (core/print.rs has the format), and the
    /// desugarer's diagnostics.
    pub fn desugared(files: &[Parse]) -> (String, Vec<Diagnostic>) {
        let symbols = Symbols::collect(files);
        let (program, diags) = super::desugar(files, &symbols);
        let printer = Printer {
            sources: files.iter().map(Parse::source).collect(),
            kinds: kind_names(files),
            within: Default::default(),
            seen: Default::default(),
        };
        (printer.program(&program), diags)
    }

    /// Each CST-linked origin that more than one expression, place, call,
    /// spawn or pattern of the Core of `files` carries, as `file:start..end
    /// KIND "text"`: such a pair would write one side-table entry twice
    /// (part 12 ▸ The pipeline). The printed Core hides same-origin
    /// nesting, so goldens cannot show it.
    pub fn shared_cst_origins(files: &[Parse]) -> Vec<String> {
        use ldh_ir::ast::Link;

        let symbols = Symbols::collect(files);
        let (program, _) = super::desugar(files, &symbols);
        let printer = Printer {
            sources: files.iter().map(Parse::source).collect(),
            kinds: kind_names(files),
            within: Default::default(),
            seen: Default::default(),
        };
        printer.program(&program);
        let mut count: HashMap<_, (usize, ldh_ir::ast::Origin)> = HashMap::new();
        for o in printer.seen.borrow().iter() {
            if let Link::Cst(k) = o.link {
                count
                    .entry((o.file.0, o.span.start, o.span.end, k.0))
                    .or_insert((0, *o))
                    .0 += 1;
            }
        }
        let mut out: Vec<String> = count
            .into_values()
            .filter(|(n, _)| *n > 1)
            .map(|(n, o)| {
                format!(
                    "{}:{}..{} {} (x{n})",
                    o.file.0,
                    o.span.start,
                    o.span.end,
                    printer.origin(&o)
                )
            })
            .collect();
        out.sort();
        out
    }

    /// The desugarer's diagnostics alone, with no printing: the deep
    /// programs of the stack tests.
    pub fn desugar_diagnostics(files: &[Parse]) -> Vec<Diagnostic> {
        let symbols = Symbols::collect(files);
        super::desugar(files, &symbols).1
    }

    /// What the resolver gives for a program (core_lang/resolve/).
    pub struct ResolvedNames {
        /// The `resolutions` entries it records, keyed as today's checker
        /// keys them.
        pub table: HashMap<crate::NodeKey, crate::Resolution>,
        /// Every name it resolved, hidden ones included, in walk order, as
        /// `name -> what`.
        pub names: Vec<String>,
        pub diagnostics: Vec<Diagnostic>,
        /// Where its resolution disagrees with a decision the desugarer
        /// made from its own scopes (core_lang/resolve/drift.rs).
        pub drift: Vec<String>,
    }

    /// The resolver's table, names, diagnostics and drift for `files`.
    pub fn resolved(files: &[Parse]) -> ResolvedNames {
        use ldh_ir::ast::Link;

        use super::resolve::Res;

        let symbols = Symbols::collect(files);
        let (program, _) = super::desugar(files, &symbols);
        let r = super::resolve::resolve(files, &symbols, &program);
        let kinds = node_kinds(files);
        let table = r
            .table
            .iter()
            .map(|(k, v)| {
                let key = crate::NodeKey {
                    file: k.file,
                    start: k.start,
                    end: k.end,
                    kind: kinds[&k.kind.0],
                };
                (key, v.clone())
            })
            .collect();
        let names = r
            .names
            .iter()
            .map(|n| {
                let hidden = match n.origin.link {
                    Link::Hidden(_) => " (hidden)",
                    Link::Cst(_) => "",
                };
                let what = match n.res {
                    Res::Local(s) => format!("local {}", s.0),
                    Res::Param(i) => format!("param {i}"),
                    Res::Temp(s) => format!("temp {}", s.0),
                    Res::OwnerField => "owner field".into(),
                    Res::ActorField => "actor field".into(),
                    Res::SelfActor => "self".into(),
                    Res::Item(d) => format!("item {d:?}"),
                    Res::Builtin => "builtin".into(),
                    Res::Unknown => "unknown".into(),
                };
                format!("{}{hidden} -> {what}", n.text)
            })
            .collect();
        ResolvedNames {
            table,
            names,
            diagnostics: r.diags,
            drift: r.drift,
        }
    }

    /// Each CST kind's discriminant in `files`, to its kind.
    fn node_kinds(files: &[Parse]) -> HashMap<u16, ldh_syntax::NodeKind> {
        let mut out = HashMap::new();
        for f in files {
            let mut stack = vec![Node::new(f.root(), f.source())];
            while let Some(n) = stack.pop() {
                out.entry(n.kind() as u16).or_insert(n.kind());
                stack.extend(n.children());
            }
        }
        out
    }

    /// Each CST kind's discriminant in `files`, to its name: every origin
    /// links a node of these files, so the map names them all.
    fn kind_names(files: &[Parse]) -> HashMap<u16, String> {
        let mut out = HashMap::new();
        for f in files {
            let mut stack = vec![Node::new(f.root(), f.source())];
            while let Some(n) = stack.pop() {
                out.entry(n.kind() as u16)
                    .or_insert_with(|| format!("{:?}", n.kind()));
                stack.extend(n.children());
            }
        }
        out
    }
}
