//! The core language (design part 12 ▸ The core language) and the
//! desugarer that makes it from the CST (▸ The sugar table). Private to
//! ldh-check: the elaborator is its only reader. Not wired into
//! [`crate::check`] yet (plan `project/2026-11-12-core-language-plan.md`);
//! [`debug`] is the test hook.

mod desugar;
mod print;
mod print_stmt;
// Fields the elaborator will read (later leaves); the desugarer only writes them.
#[allow(dead_code)]
pub(crate) mod stmt;
#[allow(dead_code)]
pub(crate) mod tree;

pub(crate) use desugar::desugar;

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

    /// The Core of `files`, printed (core/print.rs has the format), and the
    /// desugarer's diagnostics.
    pub fn desugared(files: &[Parse]) -> (String, Vec<Diagnostic>) {
        let symbols = Symbols::collect(files);
        let (program, diags) = super::desugar(files, &symbols);
        let printer = Printer {
            sources: files.iter().map(Parse::source).collect(),
            kinds: kind_names(files),
            within: Default::default(),
        };
        (printer.program(&program), diags)
    }

    /// The desugarer's diagnostics alone, with no printing: the deep
    /// programs of the stack tests.
    pub fn desugar_diagnostics(files: &[Parse]) -> Vec<Diagnostic> {
        let symbols = Symbols::collect(files);
        super::desugar(files, &symbols).1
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
