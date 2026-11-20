//! L-LONG-FILE (08 ▸ Lint catalog; the house principle of readable file
//! sizes): a file of 400 lines or more, "a module stays under 400". At the
//! file's start, naming the file as its last path component, as 08's
//! example does (`battle.ldh`); the location already gives the path.

use ldh_diag::{Code, Diagnostic};

use crate::Ctx;

/// The line count a module stays under.
const UNDER: usize = 400;

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for p in cx.parses {
        let lines = p.source().lines().count();
        if lines < UNDER {
            continue;
        }
        let name = p.file_name();
        let base = name.rsplit('/').next().unwrap_or(name);
        let lines = lines.to_string();
        out.push(
            Diagnostic::from_catalog(
                Code::LongFile,
                p.span(0, 0),
                &[("file", base), ("lines", &lines)],
            )
            .expect("08's template, filled with its holes"),
        );
    }
    out
}
