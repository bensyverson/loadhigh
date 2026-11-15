//! The run's warning list (rulings ▸ Eighty-eighth round 7 (e), question
//! 520 (e)): what the interpreter notices and lets the run go on past, as
//! 08's W- diagnostics, each at its statement and once per statement
//! however often it runs. `ldh run` and `ldh test` (once per site across
//! all its tests, question 571 (c)) print them on stderr and `ldh trace`
//! leaves them out (07 ▸ Verbs). The camera clamp is the first
//! (W-CAMERA-CLAMPED, view.rs).

use std::collections::HashSet;

use ldh_check::CheckedProgram;
use ldh_diag::{Code, Diagnostic, Span};
use ldh_ir::ast::Origin;

/// The warnings so far, in the order their sites first warned.
#[derive(Clone, Debug, Default)]
pub struct Warnings {
    list: Vec<Diagnostic>,
    /// Each site warned, by code, file and byte range.
    sites: HashSet<(Code, u32, u32, u32)>,
}

impl Warnings {
    pub fn list(&self) -> &[Diagnostic] {
        &self.list
    }

    /// `code`'s 08 wording with `args`, at the statement `site`, unless
    /// that statement has given it already; a write no statement made
    /// (None) has no site to name, and warns nothing.
    pub(crate) fn warn(
        &mut self,
        program: &CheckedProgram<'_>,
        code: Code,
        site: Option<&Origin>,
        args: &[(&str, &str)],
    ) {
        let Some(o) = site else { return };
        if !self
            .sites
            .insert((code, o.file.0, o.span.start, o.span.end))
        {
            return;
        }
        let at = crate::test_run::locate_in(program, o);
        let span = Span {
            file: at.file,
            start: o.span.start as usize,
            end: o.span.end as usize,
            line: at.line,
            col: at.col,
        };
        // Every caller passes exactly the code's holes.
        if let Ok(d) = Diagnostic::from_catalog(code, span, args) {
            self.list.push(d);
        }
    }
}
