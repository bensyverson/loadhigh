//! Linting one file, `t.ldh`, with every lint on.

use ldh_check::SourceFile;
use ldh_diag::{Diagnostic, Severity};
use ldh_lint::{LintOptions, lint_sources};

pub const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// What `ldh lint` reports: the errors `ldh check` finds, alone, or the lints.
pub fn lint_with(src: &str, options: &LintOptions) -> Vec<Diagnostic> {
    let files = [SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    lint_sources(&files, None, options)
        .expect("the target settles")
        .diagnostics
}

/// Every lint `src` draws; panics if the checker refuses it, so a silent
/// lint is never silence under an error.
pub fn lint(src: &str) -> Vec<Diagnostic> {
    let ds = lint_with(src, &LintOptions::default());
    let errors: Vec<_> = ds
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(
        errors.is_empty(),
        "the program must check: {errors:#?}\n{src}"
    );
    ds
}

/// The diagnostics of `code` that `src` draws.
pub fn with_code(src: &str, code: &str) -> Vec<Diagnostic> {
    lint(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

/// The one diagnostic of `code` that `src` draws.
pub fn one(src: &str, code: &str) -> Diagnostic {
    let ds = with_code(src, code);
    assert_eq!(ds.len(), 1, "one {code}: {ds:#?}\n{src}");
    ds.into_iter().next().unwrap()
}

/// Asserts `src` draws no `code`.
pub fn silent(src: &str, code: &str) {
    let ds = with_code(src, code);
    assert!(ds.is_empty(), "no {code}: {ds:#?}\n{src}");
}

/// `src` with each fix of `d` applied.
pub fn fixed(src: &str, d: &Diagnostic) -> String {
    let mut out = src.to_owned();
    let mut edits = d.fixes.clone();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}
