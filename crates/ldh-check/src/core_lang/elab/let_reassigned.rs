//! D-LET-REASSIGNED's fix (diagnostics audit ▸ Part 1, leaf `8nOxFM`):
//! where a `let` of one name, a statement or a top-level item, declares
//! the binding written, the fix turns that `let` into `var`, and the
//! remedy names its line and shows it rewritten. A loop's or a pattern's
//! binder, a destructured name (`var` takes one name) and a name an `if
//! let` or `guard let` unwrapped have no such `let`, and no fix.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::Origin;
use ldh_syntax::ast::ItemKind;

use super::super::resolve::Slot;
use super::Elab;

/// A `let` declaration D-LET-REASSIGNED's fix rewrites: its file and the
/// bytes from its `let` to its end.
#[derive(Clone, Copy, Debug)]
pub(super) struct LetDecl {
    file: u32,
    start: usize,
    end: usize,
}

impl Elab<'_, '_> {
    /// The `let` statement of one name declaring local `s`, if one does.
    pub(super) fn local_let(&self, s: Slot) -> Option<LetDecl> {
        let at: &Origin = self.frame.let_decls.get(&s)?;
        Some(LetDecl {
            file: at.file.0,
            start: at.span.start as usize,
            end: at.span.end as usize,
        })
    }

    /// The top-level `let` declaring `name`, in any file of the program.
    pub(super) fn top_level_let(&self, name: &str) -> Option<LetDecl> {
        self.files.iter().enumerate().find_map(|(file, parse)| {
            parse.file().items().find_map(|item| {
                if item.kind != ItemKind::Const || item.name().map(|n| n.text) != Some(name) {
                    return None;
                }
                let (start, end) =
                    ldh_syntax::ast::Node::new(item.syntax(), item.source_text()).range();
                Some(LetDecl {
                    file: file as u32,
                    start,
                    end,
                })
            })
        })
    }

    /// D-LET-REASSIGNED at `at` for `name`, declared by `decl` where a
    /// `let` of one name declares it: the remedy shows that declaration as
    /// a `var`, and the fix writes it; elsewhere the remedy is the bare
    /// `declare it with var`.
    pub(super) fn let_reassigned(
        &self,
        name: &str,
        at: Origin,
        decl: Option<LetDecl>,
    ) -> Diagnostic {
        let Some((line, shown, span)) = decl.and_then(|d| self.var_shown(d)) else {
            return self.let_reassigned_with(name, at, "declare it with var".to_owned());
        };
        let line = line.to_string();
        let d = self
            .catalog(
                Code::LetReassigned,
                at,
                &[("name", name), ("line", &line), ("decl", &shown)],
            )
            .with_fix(span.clone(), "let", "var")
            .expect("D-LET-REASSIGNED is fixable at a let of one name");
        // The catalog's `:line` reads in the diagnostic's own file; a `let`
        // in another names its file, as an event's declaration does.
        if decl.is_some_and(|d| d.file != at.file.0) {
            let remedy = format!("declare it with var at {}:{line}: {shown}", span.file);
            return d.with_remedy(remedy);
        }
        d
    }

    /// D-LET-REASSIGNED at `at` for `name` with its own `remedy` and no
    /// fix: 08's message, the remedy not the catalog's, whose holes name a
    /// `let` declaration there is none of.
    pub(super) fn let_reassigned_with(&self, name: &str, at: Origin, remedy: String) -> Diagnostic {
        let code = Code::LetReassigned;
        let message = ldh_diag::fill(code.message_template(), &[("name", name)])
            .expect("08's message, filled with its hole");
        Diagnostic::new(code, self.span(at.file.0, at.span), message).with_remedy(remedy)
    }

    /// `decl`'s line, its first line rewritten with `var` (` …` after it
    /// when it runs on), and the span of its `let`; None unless its text
    /// starts with the word `let`.
    fn var_shown(&self, decl: LetDecl) -> Option<(u32, String, ldh_diag::Span)> {
        let parse = self.files.get(decl.file as usize)?;
        let text = parse.source().get(decl.start..decl.end)?;
        let rest = text.strip_prefix("let")?;
        if !rest.starts_with([' ', '\t']) {
            return None;
        }
        let first = text.lines().next().unwrap_or(text).trim_end();
        let more = if first.len() < text.trim_end().len() {
            " …"
        } else {
            ""
        };
        let shown = format!("var{}{more}", &first["let".len()..]);
        let span = parse.span(decl.start, decl.start + "let".len());
        Some((span.line, shown, span))
    }
}
