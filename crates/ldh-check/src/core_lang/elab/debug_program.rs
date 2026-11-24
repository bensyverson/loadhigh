//! The elaborator's whole-program test hook: a program elaborated as the
//! checker does it (program.rs), with today's checker's verdict, printed.

use ldh_ir::ast::Printer;
use ldh_syntax::Parse;

use super::super::Today;
use super::program::elaborate;

/// What elaborating a whole program gave.
#[derive(Debug, Default)]
pub struct ProgramProbe {
    /// The typed AST, printed (ldh-ir's printer), when nothing was refused.
    pub program: Option<String>,
    /// The elaborator's diagnostics, as `CODE [text] message | remedy`.
    pub diags: Vec<String>,
    /// Each checker defect as `[text] what`.
    pub defects: Vec<String>,
    /// The desugarer's and resolver's diagnostics, by code and message.
    pub earlier: Vec<String>,
    /// Whether the walk (check.rs) gave no error of its own.
    pub old_clean: bool,
}

/// Elaborates `files` whole.
pub fn elaborated(files: &[Parse]) -> ProgramProbe {
    let checked = crate::check(files);
    let (symbols, effects) = (&checked.program.symbols, &checked.program.effects);
    let today = |old_clean| Today { old_clean, effects };
    // The checker's list holds the elaborator's diagnostics too, and its
    // defects as D-CHECKER-GAP (lib.rs ▸ checker_gaps); the walk's verdict
    // leaves them out. Matched without their edits, which the checker's
    // later passes attach (nearest.rs ▸ nearest_suggestions and others).
    let own = elaborate(files, symbols, today(true)).out.diags;
    let same = |a: &ldh_diag::Diagnostic, b: &ldh_diag::Diagnostic| {
        (a.code, &a.primary, &a.message) == (b.code, &b.primary, &b.message)
    };
    let old_clean = !checked.diagnostics.iter().any(|d| {
        d.severity == ldh_diag::Severity::Error
            && d.code != ldh_diag::Code::CheckerGap
            && !own.iter().any(|o| same(o, d))
    });
    let e = elaborate(files, symbols, today(old_clean));
    // A std module's file is numbered after the program's (std_merge.rs).
    let text = |file: u32, s: ldh_ir::ast::Span| match files.get(file as usize) {
        Some(f) => f.source()[s.start as usize..s.end as usize]
            .trim()
            .to_owned(),
        None => format!("std file {file}"),
    };
    ProgramProbe {
        program: (!e.failed).then(|| Printer::new(&e.program).program()),
        diags: e
            .out
            .diags
            .iter()
            .map(|d| super::debug::diag_line(files, d))
            .collect(),
        defects: e
            .out
            .defects
            .iter()
            .map(|d| format!("[{}] {}", text(d.origin.file.0, d.origin.span), d.what))
            .collect(),
        earlier: e
            .earlier
            .iter()
            .map(|d| format!("{} {}", d.code.name(), d.message))
            .chain(e.drift.iter().map(|d| format!("drift: {d}")))
            .collect(),
        old_clean,
    }
}
