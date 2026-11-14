//! The core language (design part 12 ▸ The core language) and the
//! desugarer that makes it from the CST (▸ The sugar table). Private to
//! ldh-check: the elaborator (elab/, ▸ Typing) is its only reader.
//! [`crate::check`] elaborates every program: the typed AST for one with
//! no error, and the diagnostics the elaborator owns (owners.rs);
//! [`debug`] is the test hook.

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
    /// The typed AST, an Error node wherever typing failed.
    pub program: ldh_ir::ast::Program,
    /// Whether anything was refused or dropped (elab/program.rs).
    pub failed: bool,
    /// Each checker defect: a form the elaborator cannot build yet, as
    /// D-CHECKER-GAP's `{what}`, at its span.
    pub defects: Vec<(ldh_diag::Span, String)>,
    /// The elaborator's own diagnostics.
    pub diags: Vec<ldh_diag::Diagnostic>,
    /// Those of them that are the only report of their fault
    /// (elab ▸ Output::sole), also in `diags`.
    pub sole: Vec<ldh_diag::Diagnostic>,
    /// The desugarer's and the Core resolver's diagnostics.
    pub earlier: Vec<ldh_diag::Diagnostic>,
    /// The diagnostics of the checks moved from the walk (elab ▸
    /// Output::kept), also in `diags`.
    pub kept: Vec<ldh_diag::Diagnostic>,
}

/// What the walk over the CST (check.rs) and the effect pass found that
/// the elaborator weighs.
#[derive(Clone, Copy)]
pub(crate) struct Today<'t> {
    /// Whether the walk gave no error of its own.
    pub old_clean: bool,
    /// Its effect facts, which judge D-EXCLUSIVITY against a callee's own
    /// writes, for D-INOUT-UNMARKED's fix (elab/call_alias.rs).
    pub effects: &'t crate::effects::EffectFacts,
}

/// Elaborates `files` (design part 12), given what the walk found.
pub(crate) fn elaborate(
    files: &[ldh_syntax::Parse],
    symbols: &crate::symbols::Symbols<'_>,
    today: Today<'_>,
) -> Elaborated {
    let e = elab::program::elaborate(files, symbols, today);
    let defects = e
        .out
        .defects
        .iter()
        .filter_map(|d| {
            let at = match files.get(d.origin.file.0 as usize) {
                Some(f) => f.span(d.origin.span.start as usize, d.origin.span.end as usize),
                // A std module's file (std_merge.rs): the program's start.
                None => files.first()?.span(0, 0),
            };
            Some((at, d.what.clone()))
        })
        .collect();
    let sole = e
        .out
        .sole
        .iter()
        .filter_map(|(file, s)| {
            let at = files
                .get(*file as usize)?
                .span(s.start as usize, s.end as usize);
            e.out.diags.iter().find(|d| d.primary == at).cloned()
        })
        .collect();
    Elaborated {
        program: e.program,
        failed: e.failed,
        defects,
        sole,
        kept: e.out.kept,
        diags: e.out.diags,
        earlier: e.earlier,
    }
}

/// The CST passes' side tables (part 12 ▸ The pipeline): every node's type
/// and every name's resolution, written by the Core resolver and the
/// elaborator for every program, errors or not.
pub(crate) struct Tables {
    pub expr_types: std::collections::HashMap<crate::NodeKey, crate::ty::Ty>,
    pub resolutions: std::collections::HashMap<crate::NodeKey, crate::Resolution>,
    /// The members `expr_types` records Unknown because they read through a
    /// name an `if let` or `guard let` narrowed
    /// ([`crate::CheckedProgram::narrowed_links`]).
    pub narrowed_links: std::collections::HashSet<crate::NodeKey>,
    /// [`crate::CheckedProgram::optional_passed`].
    pub optional_passed: std::collections::HashSet<crate::NodeKey>,
}

/// The side tables of `files`. The elaborator weighs the effect pass's
/// facts, which read these tables, only in diagnostics (call_alias.rs,
/// unchecked.rs), never in a type or a resolution, so it runs here with
/// none, before the effect pass, and again with them for its verdict.
pub(crate) fn tables(files: &[ldh_syntax::Parse], symbols: &crate::symbols::Symbols<'_>) -> Tables {
    let effects = crate::effects::EffectFacts::default();
    let today = Today {
        old_clean: false,
        effects: &effects,
    };
    let e = elab::program::elaborate(files, symbols, today);
    let kinds = node_kinds(files);
    let key = |k: ldh_ir::ast::CstKey| {
        kinds.get(&k.kind.0).map(|&kind| crate::NodeKey {
            file: k.file,
            start: k.start,
            end: k.end,
            kind,
        })
    };
    let mut resolutions = std::collections::HashMap::new();
    for (k, v) in e.resolved.into_iter().chain(e.out.resolutions) {
        if let Some(k) = key(k) {
            resolutions.insert(k, v);
        }
    }
    let narrowed_links = e
        .out
        .narrowed_links
        .iter()
        .filter_map(|&k| key(k))
        .collect();
    let optional_passed = e
        .out
        .optional_passed
        .iter()
        .filter_map(|&k| key(k))
        .collect();
    let mut expr_types: std::collections::HashMap<_, _> = e
        .out
        .expr_types
        .into_iter()
        .chain(e.out.unnarrowed)
        .filter_map(|(k, t)| Some((key(k)?, t)))
        .collect();
    parenthesized(files, &mut expr_types);
    Tables {
        expr_types,
        resolutions,
        narrowed_links,
        optional_passed,
    }
}

/// Gives each parenthesized expression the type of what it holds, as
/// today's tables did: the Core keeps no parentheses, so the elaborator
/// records none.
fn parenthesized(
    files: &[ldh_syntax::Parse],
    types: &mut std::collections::HashMap<crate::NodeKey, crate::ty::Ty>,
) {
    use ldh_syntax::NodeKind;
    for (i, f) in files.iter().enumerate() {
        let mut parens = Vec::new();
        let mut stack = vec![ldh_syntax::ast::Node::new(f.root(), f.source())];
        while let Some(n) = stack.pop() {
            if n.kind() == NodeKind::ParenExpr {
                parens.push(n);
            }
            stack.extend(n.children());
        }
        // Innermost first: a parenthesis inside another is found later.
        for n in parens.into_iter().rev() {
            let key = crate::NodeKey::of(i, n);
            if types.contains_key(&key) {
                continue;
            }
            let inner = n.children().next().map(|c| crate::NodeKey::of(i, c));
            if let Some(t) = inner.and_then(|k| types.get(&k)).cloned() {
                types.insert(key, t);
            }
        }
    }
}

/// Each CST kind's discriminant in `files`, to its kind: every origin
/// links a node of these files.
pub(crate) fn node_kinds(
    files: &[ldh_syntax::Parse],
) -> std::collections::HashMap<u16, ldh_syntax::NodeKind> {
    let mut out = std::collections::HashMap::new();
    for f in files {
        let mut stack = vec![ldh_syntax::ast::Node::new(f.root(), f.source())];
        while let Some(n) = stack.pop() {
            out.entry(n.kind() as u16).or_insert(n.kind());
            stack.extend(n.children());
        }
    }
    out
}

/// Each std module a program reaches, in the order the typed AST numbers
/// their files after the program's (std_merge.rs).
pub(crate) fn std_reached(
    syms: &crate::symbols::Symbols<'_>,
) -> Vec<(String, &'static crate::std_modules::StdModule)> {
    elab::std_reached(syms)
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
    pub use crate::owners::from_elaborator;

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

    /// The `resolutions` table the walk over the CST writes for its own
    /// checks (check.rs), which no pass reads since the cut-over: the
    /// oracle the resolver's table is compared with.
    pub fn walk_resolutions(files: &[Parse]) -> HashMap<crate::NodeKey, crate::Resolution> {
        crate::walk_resolutions(files)
    }

    /// The walk's own diagnostics (check.rs), before the passes after it
    /// and the elaborator: which checks no judge owns are still the walk's
    /// (question 428 (c)).
    pub fn walk_diagnostics(files: &[Parse]) -> Vec<Diagnostic> {
        crate::walk_diagnostics(files)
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
        let kinds = super::node_kinds(files);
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
