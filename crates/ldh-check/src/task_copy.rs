//! W-TASK-COPIES-ARG: a task copies its by-value arguments into its frame
//! at the call (rulings ▸ Thirty-third round 3, open question 66), so a
//! task parameter taking a record, union or array over [`LARGE`] bytes by
//! value warns at the parameter, naming the bytes. A check of the
//! declaration alone: the declarations' post-pass gives it
//! (decl_checks.rs; question 428 (c)).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Param;

use crate::symbols::Symbols;
use crate::ty::Ty;
use crate::type_size::Sizer;

/// The largest by-value task parameter that does not warn, in bytes
/// (provisional, as the ruling says).
const LARGE: u32 = 16;

/// The warning for task `task`'s by-value parameter `p` in `parse`, when
/// its type, resolved against `syms`, is an aggregate over [`LARGE`]
/// bytes. Not yet naming the item.
pub(crate) fn task_copy(
    syms: &Symbols<'_>,
    parse: &ldh_syntax::Parse,
    task: &str,
    p: Param<'_>,
) -> Option<Diagnostic> {
    let ty = syms.resolve_type(p.ty()?).ok()?;
    if !matches!(ty, Ty::Record(_) | Ty::Union(_) | Ty::Array(..)) {
        return None;
    }
    // Exact sizes only: a type whose size the design does not fix yet (a
    // `text`, an asset handle, a reference, a ring), one that holds
    // itself, or one past 32 bits never warns on a guess.
    let bytes = Sizer::new(syms)
        .size_of(&ty)
        .exact_u32()
        .filter(|&b| b > LARGE)?;
    let name = p.name()?;
    let tytext = p.ty().map_or("", |t| t.syntax().text());
    let (start, end) = p.syntax().range();
    let d = Diagnostic::from_catalog(
        Code::TaskCopiesArg,
        parse.span(start, end),
        &[
            ("task", task),
            ("param", name.text),
            ("ty", tytext),
            ("bytes", &bytes.to_string()),
        ],
    );
    Some(d.expect("08's template for W-TASK-COPIES-ARG"))
}

/// Drops each W-TASK-COPIES-ARG among `out[from..]` at a parameter whose
/// written type is D-TYPE-TOO-BIG there: one mistake, reported once
/// (review rv161 F6).
pub(crate) fn copies_of_too_big(out: &mut Vec<Diagnostic>, from: usize) {
    let too_big: Vec<(usize, usize)> = out[from..]
        .iter()
        .filter(|d| d.code == Code::TypeTooBig)
        .map(|d| (d.primary.start, d.primary.end))
        .collect();
    if too_big.is_empty() {
        return;
    }
    let mut tail = out.split_off(from);
    tail.retain(|d| {
        d.code != Code::TaskCopiesArg
            || !too_big
                .iter()
                .any(|&(s, e)| d.primary.start <= s && e <= d.primary.end)
    });
    out.append(&mut tail);
}
